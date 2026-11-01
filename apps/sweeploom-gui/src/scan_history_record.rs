//! Recording finished measurements and saving the archive off the UI thread.

use std::sync::Arc;

use super::*;

/// Explorer history built on the scan thread. The UI folds it a slice at a time.
pub(crate) struct ExplorerFold {
    at: u64,
    samples: Vec<(PathBuf, DiskUsage, Basis)>,
    cursor: usize,
    saved: Option<SavedScan>,
}

/// Walk `report` here, not on the UI thread.
pub(crate) fn prepare_explorer(report: &InventoryReport, at: u64) -> ExplorerFold {
    ExplorerFold {
        at,
        samples: explorer_samples(report),
        cursor: 0,
        saved: Some(SavedScan {
            at,
            report: report.clone(),
        }),
    }
}

fn explorer_samples(report: &InventoryReport) -> Vec<(PathBuf, DiskUsage, Basis)> {
    let mut values = Vec::new();
    let complete = !report.capped && report.errors == 0;
    fn collect(
        node: &DirectoryNode,
        report_complete: bool,
        values: &mut Vec<(PathBuf, DiskUsage, Basis)>,
    ) {
        values.push((
            node.path.clone(),
            DiskUsage {
                bytes: node.disk_bytes(),
                logical_bytes: node.logical_bytes,
                files: node.files,
                errors: u64::from(!report_complete || node.incomplete),
                complete: report_complete && !node.incomplete,
            },
            if node.allocated_bytes.is_some() {
                Basis::Allocated
            } else {
                Basis::Logical
            },
        ));
        for child in &node.children {
            collect(child, report_complete, values);
        }
    }
    collect(&report.tree, complete, &mut values);
    values
}

impl ScanHistory {
    pub(crate) fn remember_projects(&mut self, projects: &[PathBuf]) {
        if self.archive.projects != projects {
            Arc::make_mut(&mut self.archive).projects = projects.to_vec();
            self.dirty = true;
        }
    }

    pub(crate) fn queue_explorer(&mut self, fold: ExplorerFold) {
        self.pending_explorer = Some(fold);
    }

    /// Fold at most `limit` explorer samples. True when some remain.
    pub(crate) fn drain_explorer(&mut self, limit: usize) -> bool {
        let (saved, batch, at, done) = {
            let Some(fold) = self.pending_explorer.as_mut() else {
                return false;
            };
            let saved = fold.saved.take();
            let end = fold.cursor.saturating_add(limit).min(fold.samples.len());
            let batch = fold.samples[fold.cursor..end].to_vec();
            fold.cursor = end;
            let done = fold.cursor >= fold.samples.len();
            (saved, batch, fold.at, done)
        };
        if done {
            self.pending_explorer = None;
        }
        if let Some(saved) = saved {
            self.push_scan(saved);
        }
        if !batch.is_empty() {
            self.record_batch(Source::Explorer, batch, at);
        }
        !done
    }

    fn push_scan(&mut self, saved: SavedScan) {
        let scans = &mut Arc::make_mut(&mut self.archive).scans;
        scans.push(saved);
        if scans.len() > MAX_SCANS {
            scans.remove(0);
        }
        self.dirty = true;
    }

    pub(crate) fn record_batch(
        &mut self,
        source: Source,
        values: Vec<(PathBuf, DiskUsage, Basis)>,
        at: u64,
    ) {
        // Alternative cleanup offers can share a path. They are one observation,
        // not multiple historical scans. Preserve the largest size for that path.
        let mut unique = HashMap::<PathBuf, (DiskUsage, Basis)>::new();
        for (path, usage, basis) in values {
            unique
                .entry(path)
                .and_modify(|value| {
                    if usage.bytes > value.0.bytes {
                        *value = (usage, basis);
                    }
                })
                .or_insert((usage, basis));
        }
        let truncated = {
            let archive = Arc::make_mut(&mut self.archive);
            let lookup = &mut self.lookup;
            for (path, (usage, basis)) in unique {
                let index = if let Some(&index) = lookup.get(&(source, path.clone())) {
                    index
                } else {
                    let index = archive.series.len();
                    archive.series.push(Series {
                        source,
                        path: path.clone(),
                        points: Vec::new(),
                    });
                    lookup.insert((source, path), index);
                    index
                };
                let points = &mut archive.series[index].points;
                if points.last().is_some_and(|point| point.at == at) {
                    points.pop();
                }
                points.push(Point { at, usage, basis });
                points.sort_by_key(|point| point.at);
                if points.len() > MAX_POINTS {
                    points.remove(0);
                }
            }
            let over = archive.series.len() > MAX_PATHS;
            if over {
                archive
                    .series
                    .sort_by_key(|series| std::cmp::Reverse(series.latest().at));
                archive.series.truncate(MAX_PATHS);
            }
            over
        };
        if truncated {
            self.reindex();
        }
        self.dirty = true;
    }

    pub(crate) fn record_review(&mut self, rows: &[sweeploom_dev::ReviewRow]) {
        let values = rows
            .iter()
            .map(|row| {
                let candidate = &row.candidate;
                let complete = !row.title.contains('≥')
                    && !row.title.contains(">=")
                    && !candidate
                        .evidence
                        .iter()
                        .any(|e| e.key.ends_with("capped") || e.key == "size-incomplete");
                candidate_value(candidate, complete)
            })
            .collect();
        self.record_batch(Source::Review, values, now_ms());
    }

    pub(crate) fn poll_save(&mut self) {
        if let Some(rx) = &self.writer {
            match rx.try_recv() {
                Ok(result) => {
                    self.writer = None;
                    if let Err(error) = result {
                        self.error = Some(error);
                        self.dirty = true;
                    } else {
                        self.error = None;
                    }
                }
                Err(crossbeam_channel::TryRecvError::Empty) => return,
                Err(crossbeam_channel::TryRecvError::Disconnected) => {
                    self.writer = None;
                    self.error = Some("Scan archive writer stopped unexpectedly".into());
                    self.dirty = true;
                }
            }
        }
        if !self.writable || !self.dirty || self.last_write.elapsed() < Duration::from_secs(2) {
            return;
        }
        let archive = Arc::clone(&self.archive);
        let path = self.path.clone();
        let (tx, rx) = crossbeam_channel::bounded(1);
        self.writer = Some(rx);
        self.dirty = false;
        self.last_write = Instant::now();
        std::thread::spawn(move || {
            let _ = tx.send(write_atomic(&path, &archive).map_err(|e| e.to_string()));
        });
    }

    // Complete outstanding writes on normal quit, including a scan finished in
    // the last two seconds. The old archive remains intact if a write fails.
    pub(crate) fn flush(&mut self) {
        if let Some(rx) = self.writer.take() {
            match rx.recv() {
                Ok(Ok(())) => {}
                Ok(Err(error)) => {
                    self.error = Some(error);
                    self.dirty = true;
                }
                Err(error) => {
                    self.error = Some(error.to_string());
                    self.dirty = true;
                }
            }
        }
        if self.writable && self.dirty {
            match write_atomic(&self.path, &self.archive) {
                Ok(()) => {
                    self.dirty = false;
                    self.error = None;
                }
                Err(error) => self.error = Some(error.to_string()),
            }
        }
    }
}

fn write_atomic(path: &Path, archive: &Archive) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension("json.tmp");
    let mut writer = BufWriter::new(File::create(&temp)?);
    serde_json::to_writer(&mut writer, archive).map_err(io::Error::other)?;
    writer.flush()?;
    writer.get_ref().sync_all()?;
    drop(writer);
    fs::rename(temp, path)
}
