//! `NSWorkspace` file icons, exported as PNG for the GUI.

use std::path::Path;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSWorkspace};
use objc2_foundation::{NSDictionary, NSSize, NSString};

/// 32 pt @2x. Large enough for table rows, small enough to cache.
const ICON_PX: f64 = 64.0;

#[allow(unsafe_code)]
pub(crate) fn app_icon_png(path: &Path) -> Option<Vec<u8>> {
    let text = path.to_string_lossy();
    let name = NSString::from_str(&text);
    let image = NSWorkspace::sharedWorkspace().iconForFile(&name);
    image.setSize(NSSize::new(ICON_PX, ICON_PX));
    let tiff = image.TIFFRepresentation()?;
    let rep = NSBitmapImageRep::imageRepWithData(&tiff)?;
    let properties = empty_properties();
    // SAFETY: PNG export ignores property values. An empty dictionary is the
    // documented way to ask for the default encoding.
    let data =
        unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &properties)? };
    let bytes = data.to_vec();
    bytes.starts_with(b"\x89PNG").then_some(bytes)
}

pub(crate) fn app_bundle_path(bundle_id: &str) -> Option<std::path::PathBuf> {
    let id = NSString::from_str(bundle_id);
    let url = NSWorkspace::sharedWorkspace().URLForApplicationWithBundleIdentifier(&id)?;
    Some(std::path::PathBuf::from(url.path()?.to_string()))
}

fn empty_properties() -> Retained<NSDictionary<NSString, AnyObject>> {
    let keys: [&NSString; 0] = [];
    let objects: [&AnyObject; 0] = [];
    NSDictionary::from_slices(&keys, &objects)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finder_icon_is_a_png() {
        let finder = Path::new("/System/Library/CoreServices/Finder.app");
        if !finder.is_dir() {
            return;
        }
        let png = app_icon_png(finder).expect("Finder icon");
        assert!(png.starts_with(b"\x89PNG"));
        assert!(png.len() > 32);
    }
}
