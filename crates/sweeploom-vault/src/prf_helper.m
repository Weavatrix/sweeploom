#import <AppKit/AppKit.h>
#import <AuthenticationServices/AuthenticationServices.h>
#import <Foundation/Foundation.h>

@interface Sheet : NSObject <ASAuthorizationControllerDelegate, ASAuthorizationControllerPresentationContextProviding>
@property(nonatomic, copy) NSData *prf;
@property(nonatomic, copy) NSData *credential;
@property(nonatomic, copy) NSString *failed;
@end

@implementation Sheet

- (ASPresentationAnchor)presentationAnchorForAuthorizationController:(ASAuthorizationController *)controller {
    (void)controller;
    [NSApp activateIgnoringOtherApps:YES];
    NSWindow *window = NSApp.windows.firstObject;
    if (window != nil) {
        return window;
    }
    window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 200, 80)
                                         styleMask:NSWindowStyleMaskTitled
                                           backing:NSBackingStoreBuffered
                                             defer:NO];
    window.title = @"SweepLoom";
    [window center];
    [window orderFrontRegardless];
    return window;
}

- (void)authorizationController:(ASAuthorizationController *)controller
    didCompleteWithAuthorization:(ASAuthorization *)authorization {
    (void)controller;
    id credential = authorization.credential;
    if ([credential isKindOfClass:[ASAuthorizationPlatformPublicKeyCredentialRegistration class]]) {
        ASAuthorizationPlatformPublicKeyCredentialRegistration *created = credential;
        self.credential = created.credentialID;
        self.prf = created.prf.first;
    } else if ([credential isKindOfClass:[ASAuthorizationPlatformPublicKeyCredentialAssertion class]]) {
        ASAuthorizationPlatformPublicKeyCredentialAssertion *created = credential;
        self.credential = created.credentialID;
        self.prf = created.prf.first;
    } else {
        self.failed = @"the system sheet did not return a platform passkey";
    }
    CFRunLoopStop(CFRunLoopGetMain());
}

- (void)authorizationController:(ASAuthorizationController *)controller didCompleteWithError:(NSError *)error {
    (void)controller;
    self.failed = error.localizedDescription;
    CFRunLoopStop(CFRunLoopGetMain());
}

@end

static NSData *from_hex(NSString *text) {
    if (text.length == 0 || text.length % 2 != 0) {
        return nil;
    }
    NSMutableData *out = [NSMutableData dataWithLength:text.length / 2];
    unsigned char *bytes = out.mutableBytes;
    for (NSUInteger i = 0; i < text.length; i += 2) {
        unsigned int value = 0;
        NSScanner *scanner = [NSScanner scannerWithString:[text substringWithRange:NSMakeRange(i, 2)]];
        if (![scanner scanHexInt:&value]) {
            return nil;
        }
        bytes[i / 2] = (unsigned char)value;
    }
    return out;
}

static NSString *to_hex(NSData *data) {
    const unsigned char *bytes = data.bytes;
    NSMutableString *out = [NSMutableString stringWithCapacity:data.length * 2];
    for (NSUInteger i = 0; i < data.length; i++) {
        [out appendFormat:@"%02x", bytes[i]];
    }
    return out;
}

int main(int argc, char **argv) {
    @autoreleasepool {
        if (argc < 4) {
            fputs("usage: sweeploom-prf register|assert <rp-id> <salt-hex> [credential-hex]\n", stderr);
            return 2;
        }
        NSString *mode = [NSString stringWithUTF8String:argv[1]];
        NSString *rp = [NSString stringWithUTF8String:argv[2]];
        NSData *salt = from_hex([NSString stringWithUTF8String:argv[3]]);
        if (salt.length != 32 || rp.length == 0) {
            fputs("salt must be 32 bytes of hex\n", stderr);
            return 2;
        }
        ASAuthorizationPlatformPublicKeyCredentialProvider *provider =
            [[ASAuthorizationPlatformPublicKeyCredentialProvider alloc] initWithRelyingPartyIdentifier:rp];
        NSMutableData *challenge = [NSMutableData dataWithLength:32];
        arc4random_buf(challenge.mutableBytes, 32);
        ASAuthorizationPublicKeyCredentialPRFAssertionInputValues *values =
            [[ASAuthorizationPublicKeyCredentialPRFAssertionInputValues alloc] initWithSaltInput1:salt saltInput2:nil];
        id request = nil;
        if ([mode isEqualToString:@"register"]) {
            ASAuthorizationPlatformPublicKeyCredentialRegistrationRequest *created =
                [provider createCredentialRegistrationRequestWithChallenge:challenge
                                                                      name:@"SweepLoom"
                                                                    userID:[NSData dataWithBytes:"sweeploom-vault" length:15]];
            created.prf = [[ASAuthorizationPublicKeyCredentialPRFRegistrationInput alloc] initWithInputValues:values];
            request = created;
        } else if ([mode isEqualToString:@"assert"]) {
            if (argc < 5) {
                fputs("assert needs the credential id hex\n", stderr);
                return 2;
            }
            NSData *credential = from_hex([NSString stringWithUTF8String:argv[4]]);
            if (credential.length == 0) {
                fputs("credential id hex is empty\n", stderr);
                return 2;
            }
            ASAuthorizationPlatformPublicKeyCredentialAssertionRequest *assertion =
                [provider createCredentialAssertionRequestWithChallenge:challenge];
            assertion.allowedCredentials = @[
                [[ASAuthorizationPlatformPublicKeyCredentialDescriptor alloc] initWithCredentialID:credential]
            ];
            assertion.prf = [[ASAuthorizationPublicKeyCredentialPRFAssertionInput alloc] initWithInputValues:values
                                                                                  perCredentialInputValues:nil];
            request = assertion;
        } else {
            fputs("mode is register or assert\n", stderr);
            return 2;
        }
        Sheet *sheet = [Sheet new];
        ASAuthorizationController *controller =
            [[ASAuthorizationController alloc] initWithAuthorizationRequests:@[ request ]];
        controller.delegate = sheet;
        controller.presentationContextProvider = sheet;
        [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
        [controller performRequests];
        CFRunLoopRun();
        if (sheet.failed != nil) {
            fprintf(stderr, "%s\n", sheet.failed.UTF8String);
            return 1;
        }
        if (sheet.prf.length != 32) {
            fputs("the passkey did not return a 32-byte PRF output\n", stderr);
            return 1;
        }
        if ([mode isEqualToString:@"register"]) {
            printf("%s %s\n", to_hex(sheet.credential).UTF8String, to_hex(sheet.prf).UTF8String);
        } else {
            printf("%s\n", to_hex(sheet.prf).UTF8String);
        }
        return 0;
    }
}
