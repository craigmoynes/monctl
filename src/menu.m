#import <Cocoa/Cocoa.h>
#import <Carbon/Carbon.h>

@interface MonitorMenu : NSObject
@property(nonatomic, strong) NSMenuItem *result;
@property(nonatomic, copy) NSArray<NSString *> *prefix;
@property(nonatomic) BOOL busy;
@end

@implementation MonitorMenu
// Reuse the CLI in a short-lived child so DDC waits never block AppKit.
- (void)performInput:(NSString *)source {
    if (self.busy) return;
    self.busy = YES;
    self.result.title = source ? @"Sending request…" : @"Reading input…";
    NSTask *task = [NSTask new];
    task.executableURL = NSBundle.mainBundle.executableURL;
    task.arguments = source ? [self.prefix arrayByAddingObjectsFromArray:@[source, @"--if-needed"]] : self.prefix;
    NSPipe *pipe = [NSPipe pipe];
    task.standardOutput = pipe;
    task.standardError = pipe;
    task.terminationHandler = ^(NSTask *finished) {
        NSData *data = [pipe.fileHandleForReading readDataToEndOfFile];
        NSString *message = [[[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding]
            stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet];
        dispatch_async(dispatch_get_main_queue(), ^{
            self.result.title = message.length ? message : @"No response from monctl";
            self.busy = NO;
        });
    };
    NSError *error = nil;
    if (![task launchAndReturnError:&error]) {
        self.result.title = error.localizedDescription;
        self.busy = NO;
    }
}
- (void)hdmi:(id)sender { [self performInput:@"hdmi1"]; }
- (void)usb:(id)sender { [self performInput:@"usb-c"]; }
- (void)query:(id)sender { [self performInput:nil]; }
- (BOOL)validateMenuItem:(NSMenuItem *)item { return !self.busy; }
@end

static OSStatus shortcut(EventHandlerCallRef handler, EventRef event, void *context) {
    [(__bridge MonitorMenu *)context hdmi:nil];
    return noErr;
}

void run_menu(size_t display, UInt32 key, UInt32 modifiers, const char *label) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
        MonitorMenu * __attribute__((objc_precise_lifetime)) controller = [MonitorMenu new];
        controller.prefix = display ? @[@"--display", @(display).stringValue, @"input"] : @[@"input"];
        NSStatusItem * __attribute__((objc_precise_lifetime)) item =
            [NSStatusBar.systemStatusBar statusItemWithLength:NSVariableStatusItemLength];
        item.button.title = @"monctl";
        NSMenu *menu = [NSMenu new];
        controller.result = [menu addItemWithTitle:@"Input not checked" action:NULL keyEquivalent:@""];
        [menu addItemWithTitle:@"Check current input" action:@selector(query:) keyEquivalent:@""].target = controller;
        [menu addItem:NSMenuItem.separatorItem];
        [menu addItemWithTitle:@"Switch to HDMI 1" action:@selector(hdmi:) keyEquivalent:@""].target = controller;
        [menu addItemWithTitle:@"Switch to USB-C" action:@selector(usb:) keyEquivalent:@""].target = controller;
        [menu addItem:NSMenuItem.separatorItem];
        EventTypeSpec type = {kEventClassKeyboard, kEventHotKeyReleased};
        EventHotKeyRef ref = NULL;
        OSStatus status = InstallApplicationEventHandler(shortcut, 1, &type, (__bridge void *)controller, NULL);
        if (!status) status = RegisterEventHotKey(key, modifiers, (EventHotKeyID){'mnct', 1},
                                                  GetApplicationEventTarget(), 0, &ref);
        NSString *hint = [NSString stringWithFormat:status ? @"Shortcut unavailable — %s" : @"HDMI 1 — %s", label];
        [menu addItemWithTitle:hint action:NULL keyEquivalent:@""];
        [menu addItemWithTitle:@"Quit monctl" action:@selector(terminate:) keyEquivalent:@"q"].target = NSApp;
        item.menu = menu;
        [NSApp run];
    }
}
