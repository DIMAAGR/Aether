//! Build the window on the main thread after AppKit has registered the delegate.
use super::*;

impl Controller {
    pub(super) fn launch(&self) {
        let mtm = self.mtm();
        // SAFETY: the window is not released by closing, it is owned here.
        let window = unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                frame(920.0, 640.0),
                NSWindowStyleMask::Titled
                    | NSWindowStyleMask::Closable
                    | NSWindowStyleMask::Miniaturizable
                    | NSWindowStyleMask::Resizable
                    | NSWindowStyleMask::FullSizeContentView,
                NSBackingStoreType::Buffered,
                false,
            );
            window.setReleasedWhenClosed(false);
            window
        };
        window.setToolbarStyle(NSWindowToolbarStyle::Unified);
        window.setBackgroundColor(Some(&page_color()));

        let search = NSSearchField::new(mtm);
        search.setPlaceholderString(Some(ns_string!("Search")));
        // SAFETY: the controller outlives the field, which refers to it weakly.
        unsafe { search.setDelegate(Some(ProtocolObject::from_ref(self))) };
        let sidebar = self.sidebar_table();
        let scroll = NSScrollView::new(mtm);
        scroll.setHasVerticalScroller(true);
        scroll.setAutohidesScrollers(true);
        scroll.setDrawsBackground(false);

        let split = NSSplitViewController::new(mtm);
        let side = NSViewController::new(mtm);
        side.setView(&self.sidebar_pane(&search, &sidebar));
        let side = NSSplitViewItem::sidebarWithViewController(&side);
        side.setMinimumThickness(228.0);
        side.setMaximumThickness(228.0);
        side.setCanCollapse(false);
        split.addSplitViewItem(&side);
        let detail = NSViewController::new(mtm);
        detail.setView(&scroll);
        let detail = NSSplitViewItem::splitViewItemWithViewController(&detail);
        detail.setMinimumThickness(PAGE_WIDTH + 60.0);
        split.addSplitViewItem(&detail);

        let arrow = |identifier: &'static str, image, title, action| {
            let item = NSToolbarItem::initWithItemIdentifier(
                NSToolbarItem::alloc(mtm),
                &NSString::from_str(identifier),
            );
            item.setImage(symbol(image, 13.0).as_deref());
            item.setLabel(&NSString::from_str(title));
            item.setToolTip(Some(&NSString::from_str(title)));
            item.setNavigational(true);
            item.setBordered(true);
            item.setAutovalidates(false);
            // SAFETY: the controller implements both actions and outlives the
            // item.
            unsafe {
                item.setTarget(Some(self));
                item.setAction(Some(action));
            }
            item
        };
        let arrows = [
            arrow(BACK, "chevron.left", "Back", sel!(goBack:)),
            arrow(FORWARD, "chevron.right", "Forward", sel!(goForward:)),
        ];
        let set = self.ivars().parts.set(Parts {
            window: window.clone(),
            sidebar,
            search,
            scroll,
            arrows,
        });
        assert!(set.is_ok(), "launched once");

        let toolbar = NSToolbar::initWithIdentifier(NSToolbar::alloc(mtm), ns_string!("main"));
        toolbar.setDelegate(Some(ProtocolObject::from_ref(self)));
        toolbar.setDisplayMode(NSToolbarDisplayMode::IconOnly);
        window.setToolbar(Some(&toolbar));
        window.setContentViewController(Some(&split));
        window.setContentSize(NSSize::new(920.0, 640.0));
        window.setContentMinSize(NSSize::new(900.0, 420.0));
        window.center();
        self.fill_sidebar();
        self.show();
        self.request(Job::Load);
        window.makeKeyAndOrderFront(None);
    }

    fn sidebar_table(&self) -> Retained<NSTableView> {
        let mtm = self.mtm();
        let table = NSTableView::new(mtm);
        let column =
            NSTableColumn::initWithIdentifier(NSTableColumn::alloc(mtm), ns_string!("page"));
        table.addTableColumn(&column);
        table.setHeaderView(None);
        table.setStyle(NSTableViewStyle::FullWidth);
        table.setBackgroundColor(&NSColor::clearColor());
        table.setIntercellSpacing(NSSize::ZERO);
        table.setColumnAutoresizingStyle(
            NSTableViewColumnAutoresizingStyle::LastColumnOnlyAutoresizingStyle,
        );
        table.setAllowsEmptySelection(true);
        table.setAccessibilityLabel(Some(ns_string!("Sections")));
        // SAFETY: the controller outlives the table, which refers to it weakly.
        unsafe {
            table.setDataSource(Some(ProtocolObject::from_ref(self)));
            table.setDelegate(Some(ProtocolObject::from_ref(self)));
        }
        table
    }

    fn sidebar_pane(&self, search: &NSSearchField, table: &NSTableView) -> Retained<NSView> {
        let mtm = self.mtm();
        let pane = NSView::new(mtm);
        let scroll = NSScrollView::new(mtm);
        scroll.setDocumentView(Some(table));
        scroll.setDrawsBackground(false);
        scroll.setHasVerticalScroller(true);
        scroll.setAutohidesScrollers(true);
        scroll.setAutomaticallyAdjustsContentInsets(false);
        for view in [search as &NSView, &scroll] {
            view.setTranslatesAutoresizingMaskIntoConstraints(false);
            pane.addSubview(view);
        }
        let top = pane.safeAreaLayoutGuide().topAnchor();
        activate(&[
            search
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&pane.leadingAnchor(), 12.0),
            search
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&pane.trailingAnchor(), -12.0),
            search
                .topAnchor()
                .constraintEqualToAnchor_constant(&top, 2.0),
            scroll
                .topAnchor()
                .constraintEqualToAnchor_constant(&search.bottomAnchor(), 10.0),
            scroll
                .leadingAnchor()
                .constraintEqualToAnchor(&pane.leadingAnchor()),
            scroll
                .trailingAnchor()
                .constraintEqualToAnchor(&pane.trailingAnchor()),
            scroll
                .bottomAnchor()
                .constraintEqualToAnchor(&pane.bottomAnchor()),
        ]);
        pane
    }
}
