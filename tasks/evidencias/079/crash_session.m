// Drives the production crash panel from inside the launcher process. The
// general pasteboard and URL opening are redirected, so the check neither
// reads the user's clipboard nor leaves the machine.
#import <AppKit/AppKit.h>
#import <objc/runtime.h>

static NSPasteboard *board;
static NSURL *opened;
static int panels;

static NSPasteboard *general(id self, SEL _cmd) { return board; }
static BOOL openURL(id self, SEL _cmd, NSURL *url) { opened = url; return YES; }

static void fail(NSString *reason) {
    printf("failure: %s\n", reason.UTF8String);
    fflush(stdout);
    _exit(4);
}

static id find(id element, NSString *label, int depth) {
    if (depth > 24) return nil;
    if ([element respondsToSelector:@selector(accessibilityRole)]
            && [[element accessibilityRole] isEqual:NSAccessibilityButtonRole]) {
        NSString *title = [element respondsToSelector:@selector(accessibilityTitle)] ? [element accessibilityTitle] : nil;
        NSString *name = [element respondsToSelector:@selector(accessibilityLabel)] ? [element accessibilityLabel] : nil;
        if ([title isEqual:label] || [name isEqual:label]) return element;
    }
    if (![element respondsToSelector:@selector(accessibilityChildren)]) return nil;
    for (id child in [element accessibilityChildren]) {
        id match = find(child, label, depth + 1);
        if (match) return match;
    }
    return nil;
}

static void dump(id element, int depth) {
    if (depth > 12) return;
    printf("%*s%s role=%s label=%s\n", depth * 2, "", object_getClassName(element),
        [element respondsToSelector:@selector(accessibilityRole)] ? [[element accessibilityRole] description].UTF8String : "-",
        [element respondsToSelector:@selector(accessibilityLabel)] ? [[element accessibilityLabel] description].UTF8String : "-");
    if ([element respondsToSelector:@selector(accessibilityChildren)])
        for (id child in [element accessibilityChildren]) dump(child, depth + 1);
}

static void press(NSWindow *panel, NSString *label) {
    id button = find(panel.contentView, label, 0);
    if (!button) dump(panel.contentView, 0);
    if (!button) fail([@"button " stringByAppendingString:label]);
    if (![button accessibilityPerformPress]) fail([@"press " stringByAppendingString:label]);
}

static void check(NSTimer *timer) {
    NSWindow *panel = NSApp.modalWindow;
    static NSWindow *seen;
    if (!panel || ![panel.title isEqual:@"Aether Crash"] || panel == seen) return;
    // SwiftUI builds its accessibility tree only for an assistive client.
    static int waits;
    if (waits++ == 0) {
        SEL enable = NSSelectorFromString(@"accessibilitySetValue:forAttribute:");
        ((void (*)(id, SEL, id, id))[NSApp methodForSelector:enable])(NSApp, enable, @YES, @"AXEnhancedUserInterface");
        [panel.contentView accessibilityChildren];
    }
    if (waits < 4) return;
    waits = 0;
    seen = panel;
    panels++;
    printf("panel %d uptime=%.1f\n", panels, NSProcessInfo.processInfo.systemUptime);
    press(panel, @"Copiar");
    printf("copied<<\n%s\n>>\n", [board stringForType:NSPasteboardTypeString].UTF8String ?: "");
    press(panel, @"Relatar problema");
    printf("opened=%s\n", opened.absoluteString.UTF8String ?: "");
    fflush(stdout);
    press(panel, panels == 1 ? @"Reabrir" : @"Fechar");
}

__attribute__((constructor)) static void arm(void) {
    board = [NSPasteboard pasteboardWithUniqueName];
    method_setImplementation(class_getClassMethod(NSPasteboard.class, @selector(generalPasteboard)), (IMP)general);
    method_setImplementation(class_getInstanceMethod(NSWorkspace.class, @selector(openURL:)), (IMP)openURL);
    NSTimer *timer = [NSTimer timerWithTimeInterval:0.25 repeats:YES block:^(NSTimer *t) { check(t); }];
    [NSRunLoop.mainRunLoop addTimer:timer forMode:NSRunLoopCommonModes];
    [NSRunLoop.mainRunLoop addTimer:timer forMode:NSModalPanelRunLoopMode];
}
