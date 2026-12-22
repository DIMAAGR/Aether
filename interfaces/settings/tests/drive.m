// Drives Aether Settings from inside its own process, for gui.py. It is loaded
// only into the unsigned test executable. The controls get the same actions a
// click sends, and the window photographs itself, so the test needs neither
// Accessibility nor Screen Recording access to the Mac.
#import <AppKit/AppKit.h>
#import <dlfcn.h>
#import <objc/runtime.h>

typedef CGImageRef (*Shoot)(CGRect, uint32_t, uint32_t, uint32_t);

static NSWindow *window(void) {
    for (NSWindow *w in NSApp.windows)
        if (w.toolbar) return w;
    return nil;
}

static void walk(NSView *view, void (^visit)(NSView *)) {
    if (view.hidden) return;
    visit(view);
    for (NSView *child in view.subviews) walk(child, visit);
}

static NSView *find(Class kind, BOOL (^match)(id)) {
    __block NSView *found = nil;
    walk(window().contentView, ^(NSView *view) {
        if (!found && [view isKindOfClass:kind] && match(view)) found = view;
    });
    return found;
}

static NSString *texts(void) {
    NSMutableArray *all = [NSMutableArray array];
    walk(window().contentView, ^(NSView *view) {
        if ([view isKindOfClass:NSPopUpButton.class])
            [all addObject:[NSString stringWithFormat:@"[%@: %@%@]", view.accessibilityLabel,
                            ((NSPopUpButton *)view).titleOfSelectedItem,
                            ((NSControl *)view).enabled ? @"" : @" disabled"]];
        else if ([view isKindOfClass:NSSwitch.class])
            [all addObject:[NSString stringWithFormat:@"[switch %@%@]",
                            ((NSSwitch *)view).state ? @"on" : @"off",
                            ((NSControl *)view).enabled ? @"" : @" disabled"]];
        else if ([view isKindOfClass:NSButton.class] && !((NSButton *)view).transparent && ((NSButton *)view).title.length)
            [all addObject:[NSString stringWithFormat:@"<%@%@>", view.accessibilityLabel,
                            ((NSControl *)view).enabled ? @"" : @" disabled"]];
        else if ([view isKindOfClass:NSTextField.class] && ((NSTextField *)view).stringValue.length)
            [all addObject:((NSTextField *)view).stringValue];
    });
    // A question or an error waits over the window.
    walk(window().attachedSheet.contentView, ^(NSView *view) {
        if ([view isKindOfClass:NSTextField.class] && ((NSTextField *)view).stringValue.length)
            [all addObject:[@"sheet: " stringByAppendingString:((NSTextField *)view).stringValue]];
    });
    return [all componentsJoinedByString:@"\n"];
}

static NSString *run(NSString *line) {
    NSRange space = [line rangeOfString:@" "];
    NSString *verb = space.length ? [line substringToIndex:space.location] : line;
    NSString *rest = space.length ? [line substringFromIndex:space.location + 1] : @"";
    NSWindow *w = window();
    if (!w) return @"error no window";
    if ([verb isEqual:@"text"])
        return [NSString stringWithFormat:@"%@\n%@", w.title, texts()];
    if ([verb isEqual:@"theme"]) {
        NSApp.appearance = [NSAppearance appearanceNamed:
            [rest isEqual:@"dark"] ? NSAppearanceNameDarkAqua : NSAppearanceNameAqua];
        return @"ok";
    }
    if ([verb isEqual:@"side"] || [verb isEqual:@"open"]) {
        if ([verb isEqual:@"side"]) {
            NSTableView *table = (id)find(NSTableView.class, ^BOOL(id v) { return YES; });
            for (NSInteger row = 0; row < table.numberOfRows; row++) {
                NSTableCellView *cell = [table viewAtColumn:0 row:row makeIfNecessary:YES];
                if (![cell isKindOfClass:NSTableCellView.class] || ![cell.textField.stringValue isEqual:rest]) continue;
                [table selectRowIndexes:[NSIndexSet indexSetWithIndex:row] byExtendingSelection:NO];
                return @"ok";
            }
            return @"error no such section";
        }
        NSButton *button = (id)find(NSButton.class, ^BOOL(NSButton *v) {
            return v.transparent && [v.accessibilityLabel hasPrefix:rest];
        });
        if (!button) return @"error no such row";
        [button performClick:nil];
        return @"ok";
    }
    if ([verb isEqual:@"reload"]) {  // What coming back to the window does.
        [NSNotificationCenter.defaultCenter postNotificationName:NSApplicationDidBecomeActiveNotification object:NSApp];
        return @"ok";
    }
    if ([verb isEqual:@"press"]) {  // press LABEL OF THE BUTTON
        NSButton *button = (id)find(NSButton.class, ^BOOL(NSButton *v) {
            return !v.transparent && [v.accessibilityLabel isEqual:rest];
        });
        if (!button) return @"error no such button";
        if (!button.enabled) return @"refused disabled";
        [button performClick:nil];
        return @"ok";
    }
    if ([verb isEqual:@"answer"]) {  // answer TITLE OF THE SHEET BUTTON
        __block NSButton *button = nil;
        walk(w.attachedSheet.contentView, ^(NSView *v) {
            if ([v isKindOfClass:NSButton.class] && [((NSButton *)v).title isEqual:rest]) button = (id)v;
        });
        if (!button) return @"error no such answer";
        [button performClick:nil];
        return @"ok";
    }
    if ([verb isEqual:@"choose"]) {  // choose TITLE|LABEL OF THE MENU
        NSArray *part = [rest componentsSeparatedByString:@"|"];
        NSPopUpButton *menu = (id)find(NSPopUpButton.class, ^BOOL(NSPopUpButton *v) {
            return [v.accessibilityLabel isEqual:part[1]];
        });
        NSMenuItem *item = [menu itemWithTitle:part[0]];
        if (!item) return @"error no such choice";
        if (!item.enabled) return @"refused disabled";
        [menu selectItem:item];
        [menu sendAction:menu.action to:menu.target];
        return @"ok";
    }
    if ([verb isEqual:@"search"]) {
        NSSearchField *field = (id)find(NSSearchField.class, ^BOOL(id v) { return YES; });
        field.stringValue = rest;
        [NSNotificationCenter.defaultCenter postNotificationName:NSControlTextDidChangeNotification object:field];
        return @"ok";
    }
    if ([verb isEqual:@"arrow"]) {
        for (NSToolbarItem *item in w.toolbar.items)
            if ([item.itemIdentifier isEqual:rest]) {
                if (!item.enabled) return @"refused disabled";
                [NSApp sendAction:item.action to:item.target from:item];
                return @"ok";
            }
        return @"error no such arrow";
    }
    if ([verb isEqual:@"shot"]) {
        // Unavailable in the SDK headers, still what a process may use for its
        // own windows without asking for access to the screen.
        Shoot shoot = (Shoot)dlsym(RTLD_DEFAULT, "CGWindowListCreateImage");
        CGImageRef image = shoot && w.visible ? shoot(CGRectNull, kCGWindowListOptionIncludingWindow,
                                         (uint32_t)w.windowNumber, kCGWindowImageBoundsIgnoreFraming) : NULL;
        NSBitmapImageRep *rep;
        if (image) {
            rep = [[NSBitmapImageRep alloc] initWithCGImage:image];
        } else {
            NSView *frame = w.contentView.superview;
            rep = [frame bitmapImageRepForCachingDisplayInRect:frame.bounds];
            [frame cacheDisplayInRect:frame.bounds toBitmapImageRep:rep];
        }
        [[rep representationUsingType:NSBitmapImageFileTypePNG properties:@{}] writeToFile:rest atomically:YES];
        return image ? @"ok window" : @"ok view";
    }
    if ([verb isEqual:@"scroll"]) {
        __block NSScrollView *page = nil;
        walk(w.contentView, ^(NSView *v) { if ([v isKindOfClass:NSScrollView.class]) page = (id)v; });
        [page.documentView scrollPoint:NSMakePoint(0, rest.doubleValue)];
        return @"ok";
    }
    return @"error unknown command";
}

__attribute__((constructor)) static void start(void) {
    if (!getenv("AETHER_SETTINGS_DRIVE")) return;
    if (getenv("AETHER_SETTINGS_HIDDEN")) {
        // No window on screen and no Dock icon: layout and behavior only.
        method_setImplementation(class_getInstanceMethod(NSWindow.class, @selector(makeKeyAndOrderFront:)),
                                 imp_implementationWithBlock(^(id w, id sender) {}));
        Method policy = class_getInstanceMethod(NSApplication.class, @selector(setActivationPolicy:));
        BOOL (*set)(id, SEL, NSInteger) = (void *)method_getImplementation(policy);
        method_setImplementation(policy, imp_implementationWithBlock(^BOOL(id app, NSInteger wanted) {
            return set(app, @selector(setActivationPolicy:), NSApplicationActivationPolicyProhibited);
        }));
    }
    unsetenv("DYLD_INSERT_LIBRARIES");  // Not for the CLI this process starts.
    [NSThread detachNewThreadWithBlock:^{
        char line[4096];
        while (fgets(line, sizeof line, stdin)) {
            NSString *text = [@(line) stringByTrimmingCharactersInSet:NSCharacterSet.newlineCharacterSet];
            __block NSString *answer;
            dispatch_sync(dispatch_get_main_queue(), ^{ answer = run(text); });
            printf("%s\n.\n", answer.UTF8String);
            fflush(stdout);
        }
        dispatch_sync(dispatch_get_main_queue(), ^{ [NSApp terminate:nil]; });
    }];
}
