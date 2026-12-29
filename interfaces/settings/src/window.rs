//! The window and its controller: sidebar, history, pages and the actions the
//! user takes in them. All state lives on the main thread. One worker thread
//! talks to the CLI, so requests are applied in the order they were made.
use crate::{
    cli::{Cli, Snapshot},
    model::*,
    views::*,
};
use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, NSObject, ProtocolObject},
    sel,
};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::{
    cell::{Cell, OnceCell, RefCell},
    sync::{Arc, mpsc},
};

const MARK: &[u8] = include_bytes!("../../../assets/brand/aether-mark.png");
const EFFECT: &str = "An open app gets new access as soon as it asks again. It loses access when it closes, and this window offers to close it. Allowing access doesn't connect your Mac's photos, contacts, camera, microphone or location yet.";

const SEPARATE: &str = "This copy of Aether Settings saves your choices, but the apps installed on this Mac open with another Aether build. They follow the choices once that build is updated.";

/// Tags of the choice menu.
const UNSET: isize = 0;
const ALLOW: isize = 1;
const DENY: isize = 2;
const DISPLAY_ONLY: isize = -1;

/// Always on the page of the option, and again before it is switched on.
const MICROG_WARNING: &str = "AVISO (ADR 104 — não recomendado sem necessidade):\n\n• Aplicativos passarão a confiar no microG oficial (com.google.android.gms) e no microG Companion oficial (com.android.vending), ambos com SHA-256 9bd06727…14165, como se fossem assinados pelo Google.\n• Os dados e contas entregues a eles não passam pelo Google Play Services ou Play Store originais.\n• Alguns serviços do Google podem recusar ou limitar a conta.\n• Isso não altera a certificação do aparelho nem vereditos do Play Integrity.\n• Instalação, atualização e permissões por assinatura continuam usando sempre a assinatura verdadeira.\n• Você pode desligar esta opção a qualquer momento.";

enum Job {
    Load,
    Profile(ProfileRequest),
    Decide {
        package: String,
        permissions: Vec<String>,
        decision: Option<Decision>,
        revokes: bool,
    },
    /// Read what would go, to ask before it goes.
    Preview {
        loss: Loss,
        package: String,
    },
    Lose {
        loss: Loss,
        package: String,
    },
    Stop(String),
    ResetEnvironment(String),
    RemoveAccount { account_type: String, name: String },
    RevokeAccount { account: Arc<AccountIdentity>, package: String },
    SetZoom(u32),
    SetShape(WindowShape),
    ResetWindow(String),
    SetGraphics(GraphicsEngine),
    SetMicrog(bool),
}

enum Answer {
    Loaded(Result<Snapshot, String>),
    Profile(ProfileRequest, Result<ProfileState, ()>),
    Preview {
        loss: Loss,
        package: String,
        preview: Preview,
    },
    /// An app lost an access it had.
    Revoked(String),
    Refused {
        what: String,
        why: String,
    },
}

enum Content {
    Loading,
    Failed(String),
    Ready(Snapshot),
}

/// What a control on the current page refers to, by tag.
enum Target {
    Open(Page),
    Profile(String, ProfileAction),
    Choice { package: String, category: Category },
    Launch(String),
    Stop(String),
    Lose { loss: Loss, package: String },
    ResetEnvironment(Environment),
    RemoveAccount(Arc<AccountIdentity>),
    RevokeAccount { account: Arc<AccountIdentity>, package: String },
    ZoomControl,
    ShapeControl,
    ResetWindow(String),
    GraphicsControl,
    SetMicrog(bool),
}

/// Views created once, when the application finishes launching.
struct Parts {
    window: Retained<NSWindow>,
    sidebar: Retained<NSTableView>,
    search: Retained<NSSearchField>,
    scroll: Retained<NSScrollView>,
    arrows: [Retained<NSToolbarItem>; 2],
}

pub struct State {
    jobs: mpsc::Sender<Job>,
    parts: OnceCell<Parts>,
    content: RefCell<Content>,
    profile: RefCell<ProfilePanel>,
    history: RefCell<History>,
    rows: RefCell<Vec<Row>>,
    targets: RefCell<Vec<Target>>,
    /// The page on screen, to keep its scroll position when it is redrawn.
    shown: RefCell<Option<Page>>,
    /// Set while the code, not the user, moves the sidebar selection.
    syncing: Cell<bool>,
}

thread_local! {
    static CONTROLLER: OnceCell<Retained<Controller>> = const { OnceCell::new() };
}

const BACK: &str = "back";
const FORWARD: &str = "forward";

define_class!(
    // SAFETY: NSObject has no subclassing requirements. Controller has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = State]
    pub struct Controller;

    // SAFETY: NSObjectProtocol has no safety requirements.
    unsafe impl NSObjectProtocol for Controller {}

    // SAFETY: every signature below matches its declaration in AppKit.
    unsafe impl NSApplicationDelegate for Controller {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn finished_launching(&self, _: &NSNotification) {
            self.launch();
        }

        #[unsafe(method(applicationDidBecomeActive:))]
        fn became_active(&self, _: &NSNotification) {
            // The record or the installed apps may have changed meanwhile. The
            // first reading is already under way.
            if !matches!(*self.ivars().content.borrow(), Content::Loading) {
                self.request(Job::Load);
            }
        }

        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn quits_with_window(&self, _: &NSApplication) -> bool {
            true
        }

        #[unsafe(method(application:openURLs:))]
        fn open_urls(&self, _: &NSApplication, urls: &NSArray<NSURL>) {
            let page = urls
                .iter()
                .filter_map(|url| link(&url.absoluteString()?.to_string()))
                .last();
            if let Some(page) = page {
                self.visit(page);
            }
        }
    }

    // SAFETY: as above.
    unsafe impl NSControlTextEditingDelegate for Controller {
        #[unsafe(method(controlTextDidChange:))]
        fn search_changed(&self, _: &NSNotification) {
            self.fill_sidebar();
        }
    }

    // SAFETY: as above.
    unsafe impl NSTextFieldDelegate for Controller {}
    // SAFETY: as above.
    unsafe impl NSSearchFieldDelegate for Controller {}

    // SAFETY: as above.
    unsafe impl NSTableViewDataSource for Controller {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn row_count(&self, _: &NSTableView) -> isize {
            self.ivars().rows.borrow().len() as isize
        }
    }

    // SAFETY: as above.
    unsafe impl NSTableViewDelegate for Controller {
        #[unsafe(method_id(tableView:viewForTableColumn:row:))]
        fn row_view(
            &self,
            _: &NSTableView,
            _: Option<&NSTableColumn>,
            row: isize,
        ) -> Option<Retained<NSView>> {
            self.row(row).and_then(|row| self.sidebar_cell(row))
        }

        #[unsafe(method_id(tableView:rowViewForRow:))]
        fn row_background(&self, _: &NSTableView, _: isize) -> Option<Retained<NSTableRowView>> {
            Some(Retained::into_super(SidebarRow::new(self.mtm())))
        }

        #[unsafe(method(tableView:heightOfRow:))]
        fn row_height(&self, _: &NSTableView, row: isize) -> f64 {
            match self.row(row) {
                Some(Row::Identity) => 44.0,
                Some(Row::Gap) => 11.0,
                _ => 29.0,
            }
        }

        #[unsafe(method(tableView:shouldSelectRow:))]
        fn row_selectable(&self, _: &NSTableView, row: isize) -> bool {
            matches!(self.row(row), Some(Row::Page(_)))
        }

        #[unsafe(method(tableViewSelectionDidChange:))]
        fn selection_changed(&self, _: &NSNotification) {
            if self.ivars().syncing.get() {
                return;
            }
            let selected = self.parts().sidebar.selectedRow();
            if let Some(Row::Page(page)) = self.row(selected) {
                self.visit(page);
            }
        }
    }

    // SAFETY: as above.
    unsafe impl NSToolbarDelegate for Controller {
        #[unsafe(method_id(toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:))]
        fn toolbar_item(
            &self,
            _: &NSToolbar,
            identifier: &NSToolbarItemIdentifier,
            _: bool,
        ) -> Option<Retained<NSToolbarItem>> {
            let arrows = &self.parts().arrows;
            arrows
                .iter()
                .find(|item| &*item.itemIdentifier() == identifier)
                .cloned()
        }

        #[unsafe(method_id(toolbarDefaultItemIdentifiers:))]
        fn default_items(&self, _: &NSToolbar) -> Retained<NSArray<NSToolbarItemIdentifier>> {
            toolbar_items()
        }

        #[unsafe(method_id(toolbarAllowedItemIdentifiers:))]
        fn allowed_items(&self, _: &NSToolbar) -> Retained<NSArray<NSToolbarItemIdentifier>> {
            toolbar_items()
        }
    }

    impl Controller {
        #[unsafe(method(goBack:))]
        fn go_back(&self, _: Option<&AnyObject>) {
            self.go(false);
        }

        #[unsafe(method(goForward:))]
        fn go_forward(&self, _: Option<&AnyObject>) {
            self.go(true);
        }

        #[unsafe(method(find:))]
        fn find(&self, _: Option<&AnyObject>) {
            let parts = self.parts();
            parts.window.makeFirstResponder(Some(&parts.search));
        }

        #[unsafe(method(openRow:))]
        fn open_row(&self, sender: &NSButton) {
            let page = match self.ivars().targets.borrow().get(sender.tag() as usize) {
                Some(Target::Open(page)) => page.clone(),
                _ => return,
            };
            self.visit(page);
        }

        #[unsafe(method(act:))]
        fn act(&self, sender: &NSButton) {
            self.perform(sender);
        }

        #[unsafe(method(choose:))]
        fn choose(&self, sender: &NSPopUpButton) {
            self.record(sender);
        }

        #[unsafe(method(pickSegment:))]
        fn pick_segment(&self, sender: &NSSegmentedControl) {
            self.pick_display_segment(sender);
        }
    }
);

fn toolbar_items() -> Retained<NSArray<NSToolbarItemIdentifier>> {
    // SAFETY: a constant exported by AppKit.
    let separator = unsafe { NSToolbarSidebarTrackingSeparatorItemIdentifier };
    NSArray::from_slice(&[separator, ns_string!(BACK), ns_string!(FORWARD)])
}

fn size_text(bytes: u64) -> String {
    match bytes {
        0..1_000 => format!("{bytes} bytes"),
        1_000..1_000_000 => format!("{:.1} kB", bytes as f64 / 1e3),
        1_000_000..1_000_000_000 => format!("{:.1} MB", bytes as f64 / 1e6),
        _ => format!("{:.1} GB", bytes as f64 / 1e9),
    }
}

fn usage_text(usage: Usage) -> String {
    let files = if usage.files == 1 { "file" } else { "files" };
    format!("{} in {} {files}", size_text(usage.bytes), usage.files)
}

fn date_text(seconds: u64) -> String {
    let date = NSDate::dateWithTimeIntervalSince1970(seconds as f64);
    NSDateFormatter::localizedStringFromDate_dateStyle_timeStyle(
        &date,
        NSDateFormatterStyle::MediumStyle,
        NSDateFormatterStyle::ShortStyle,
    )
    .to_string()
}

fn choice_text(choice: Choice, category: Category) -> &'static str {
    match choice {
        Choice::Unset => "Not set",
        Choice::Allow if category == Category::Photos => "Allow all",
        Choice::Allow if category == Category::InstallPackages => "Permitir desta fonte",
        Choice::Allow if category == Category::BatteryOptimization => "Sem restrições",
        Choice::Allow => "Allow",
        Choice::Deny if category == Category::BatteryOptimization => "Otimizado",
        Choice::Deny => "Don't allow",
        Choice::Mixed => "Mixed",
    }
}

impl Controller {
    fn new(cli: Cli, mtm: MainThreadMarker) -> Retained<Self> {
        let (jobs, queue) = mpsc::channel();
        std::thread::spawn(move || work(&cli, &queue));
        let this = Self::alloc(mtm).set_ivars(State {
            jobs,
            parts: OnceCell::new(),
            content: RefCell::new(Content::Loading),
            profile: RefCell::default(),
            history: RefCell::new(History::new(Page::Section(Section::Privacy))),
            rows: RefCell::default(),
            targets: RefCell::default(),
            shown: RefCell::default(),
            syncing: Cell::new(false),
        });
        // SAFETY: NSObject's initializer.
        unsafe { msg_send![super(this), init] }
    }

    fn parts(&self) -> &Parts {
        self.ivars().parts.get().expect("the window exists")
    }

    fn request(&self, job: Job) {
        // The worker only ends with the process.
        let _ = self.ivars().jobs.send(job);
    }

    fn launch(&self) {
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

    fn row(&self, row: isize) -> Option<Row> {
        let row = usize::try_from(row).ok()?;
        self.ivars().rows.borrow().get(row).cloned()
    }

    fn sidebar_cell(&self, row: Row) -> Option<Retained<NSView>> {
        let mtm = self.mtm();
        let cell = NSTableCellView::new(mtm);
        let line = stack(false, 8.0, mtm);
        match row {
            Row::Gap => return None,
            Row::NoResults => {
                line.addArrangedSubview(&label("No Results", 13.0, false, Tone::Secondary, mtm));
            }
            Row::Identity => {
                line.setSpacing(10.0);
                line.addArrangedSubview(&picture(Some(MARK), 32.0, mtm));
                let text = stack(true, 0.0, mtm);
                text.addArrangedSubview(&label("Aether", 13.0, true, Tone::Primary, mtm));
                text.addArrangedSubview(&label(
                    "Android 15 runtime",
                    11.0,
                    false,
                    Tone::Secondary,
                    mtm,
                ));
                line.addArrangedSubview(&text);
            }
            Row::Page(page) => {
                let title = self.title(&page);
                let mut dimmed = false;
                match &page {
                    Page::App(package) => {
                        let content = self.ivars().content.borrow();
                        let icon = content.app(package).and_then(|app| app.icon.as_deref());
                        line.addArrangedSubview(&picture(icon, 20.0, mtm));
                    }
                    Page::Section(section) => {
                        line.addArrangedSubview(&tile(&section.look(), 20.0, mtm));
                        dimmed = section.unavailable().is_some();
                    }
                    Page::Category(category) => {
                        line.addArrangedSubview(&tile(&category.look(), 20.0, mtm));
                    }
                }
                let text = label(&title, 13.0, false, Tone::Primary, mtm);
                if dimmed {
                    // Not a color: AppKit replaces it as the selection moves.
                    text.setAlphaValue(0.5);
                }
                line.addArrangedSubview(&text);
                // SAFETY: the cell and the field share the same lifetime. The
                // outlet lets AppKit turn the text white when selected.
                unsafe { cell.setTextField(Some(&text)) };
            }
        }
        fill(&cell, &line, 18.0, 0.0);
        Some(Retained::into_super(cell))
    }

    fn title(&self, page: &Page) -> String {
        match page {
            Page::Section(section) => section.look().title.into(),
            Page::Category(category) => category.look().title.into(),
            Page::App(package) => {
                let content = self.ivars().content.borrow();
                content
                    .app(package)
                    .map_or(package.as_str(), App::name)
                    .into()
            }
        }
    }

    fn fill_sidebar(&self) {
        let parts = self.parts();
        let query = parts.search.stringValue().to_string();
        let rows = sidebar(&query, self.ivars().content.borrow().apps());
        self.ivars().rows.replace(rows);
        self.ivars().syncing.set(true);
        parts.sidebar.reloadData();
        self.ivars().syncing.set(false);
        self.sync_selection();
    }

    /// Select the entry of the page on screen, if the sidebar has it.
    fn sync_selection(&self) {
        let ivars = self.ivars();
        let page = ivars.history.borrow().current().clone();
        let find = |wanted: Page| {
            let wanted = Row::Page(wanted);
            ivars.rows.borrow().iter().position(|row| *row == wanted)
        };
        let section = Page::Section(page.section());
        let found = find(page).or_else(|| find(section));
        ivars.syncing.set(true);
        let table = &self.parts().sidebar;
        match found {
            Some(row) => {
                table.selectRowIndexes_byExtendingSelection(
                    &NSIndexSet::indexSetWithIndex(row),
                    false,
                );
            }
            // SAFETY: no sender is needed.
            None => unsafe { table.deselectAll(None) },
        }
        ivars.syncing.set(false);
    }

    fn visit(&self, page: Page) {
        // A link can arrive before the window exists.
        self.ivars().history.borrow_mut().visit(page);
        if self.ivars().parts.get().is_some() {
            self.show();
        }
    }

    fn go(&self, forward: bool) {
        if self.ivars().history.borrow_mut().go(forward) {
            self.show();
        }
    }

    /// Build the current page again.
    fn show(&self) {
        let ivars = self.ivars();
        let parts = self.parts();
        let page = ivars.history.borrow().current().clone();
        if ivars.shown.borrow().as_ref() != Some(&page) {
            ivars.profile.borrow_mut().invalidate();
        }
        parts
            .window
            .setTitle(&NSString::from_str(&self.title(&page)));
        for (item, forward) in parts.arrows.iter().zip([false, true]) {
            item.setEnabled(ivars.history.borrow().can_go(forward));
        }
        self.sync_selection();

        ivars.targets.borrow_mut().clear();
        let mtm = self.mtm();
        let body = stack(true, 0.0, mtm);
        body.setAlignment(NSLayoutAttribute::CenterX);
        for (view, space) in self.page(&page) {
            body.addArrangedSubview(&view);
            body.setCustomSpacing_afterView(space, &view);
        }
        let document = Flipped::new(mtm);
        document.setTranslatesAutoresizingMaskIntoConstraints(false);
        body.setTranslatesAutoresizingMaskIntoConstraints(false);
        document.addSubview(&body);
        let clip = parts.scroll.contentView();
        let position = clip.bounds().origin;
        parts.scroll.setDocumentView(Some(&document));
        activate(&[
            document
                .widthAnchor()
                .constraintEqualToAnchor(&clip.widthAnchor()),
            document
                .leadingAnchor()
                .constraintEqualToAnchor(&clip.leadingAnchor()),
            document
                .topAnchor()
                .constraintEqualToAnchor(&clip.topAnchor()),
            body.centerXAnchor()
                .constraintEqualToAnchor(&document.centerXAnchor()),
            body.widthAnchor().constraintEqualToConstant(PAGE_WIDTH),
            body.topAnchor()
                .constraintEqualToAnchor_constant(&document.topAnchor(), 24.0),
            body.bottomAnchor()
                .constraintEqualToAnchor_constant(&document.bottomAnchor(), -24.0),
        ]);
        parts.scroll.layoutSubtreeIfNeeded();
        let same = ivars.shown.replace(Some(page.clone())) == Some(page);
        let top = NSPoint::new(0.0, -parts.scroll.contentInsets().top);
        clip.scrollToPoint(if same { position } else { top });
        parts.scroll.reflectScrolledClipView(&clip);
    }

    /// The views of a page, each with the space below it.
    fn page(&self, page: &Page) -> Vec<(Retained<NSView>, f64)> {
        let mtm = self.mtm();
        if let Page::Section(section) = page
            && let Some(reason) = section.unavailable()
        {
            let mut views = self.header(&section.look(), "Not available yet");
            views.push((self.text(reason, 12.0), 0.0));
            return views;
        }
        let content = self.ivars().content.borrow();
        let snapshot = match &*content {
            Content::Ready(snapshot) => snapshot,
            Content::Loading => {
                return vec![(self.text("Reading installed apps…", 13.0), 0.0)];
            }
            Content::Failed(error) => {
                return vec![
                    (
                        Retained::into_super(Retained::into_super(label(
                            "Aether could not read the installed apps",
                            15.0,
                            true,
                            Tone::Primary,
                            mtm,
                        ))),
                        6.0,
                    ),
                    (self.text(error, 12.0), 0.0),
                ];
            }
        };
        let apps = &snapshot.apps;
        match page {
            Page::Section(Section::Notifications) => {
                self.category_page(Category::Notifications, apps)
            }
            Page::Category(category) => self.category_page(*category, apps),
            Page::Section(Section::Apps) => self.apps_page(apps),
            Page::Section(Section::Display) => {
                self.display_page(snapshot.zoom, snapshot.shape, snapshot.graphics)
            }
            Page::Section(Section::Storage) => self.storage_page(apps),
            Page::Section(Section::Accounts) => self.accounts_page(&snapshot.accounts, apps),
            Page::Section(Section::Microg) => self.microg_page(snapshot.microg_enabled),
            Page::Section(Section::Developer) => self.developer_page(&snapshot.environments),
            Page::Section(Section::About) => self.about_page(snapshot),
            Page::Section(_) => self.privacy_page(apps),
            Page::App(package) => match apps.iter().find(|app| app.package == *package) {
                Some(app) => self.app_page(app),
                None => vec![(
                    self.text(&format!("{package} is not installed in Aether."), 13.0),
                    0.0,
                )],
            },
        }
    }

    fn text(&self, text: &str, points: f64) -> Retained<NSView> {
        let view = paragraph(text, points, 460.0, true, self.mtm());
        Retained::into_super(Retained::into_super(view))
    }

    fn header(&self, look: &Look, description: &str) -> Vec<(Retained<NSView>, f64)> {
        let mtm = self.mtm();
        let title = label(look.title, 15.0, true, Tone::Primary, mtm);
        vec![
            (tile(look, 48.0, mtm), 12.0),
            (Retained::into_super(Retained::into_super(title)), 6.0),
            (self.text(description, 12.0), 20.0),
        ]
    }

    fn effect(&self) -> (Retained<NSView>, f64) {
        let mtm = self.mtm();
        // `bundle.sh` marks a bundle of a linked worktree. The launchers of the
        // installed apps run the command of the main checkout instead.
        let separate = NSBundle::mainBundle()
            .objectForInfoDictionaryKey(ns_string!("AetherSeparateBuild"))
            .is_some();
        let (symbol, color, title, text) = if separate {
            (
                "exclamationmark.triangle.fill",
                0xFF9500,
                "Not in effect yet",
                SEPARATE,
            )
        } else {
            (
                "info.circle.fill",
                0x007AFF,
                "Open apps keep what they already have",
                EFFECT,
            )
        };
        let look = Look {
            title: "",
            symbol,
            color,
        };
        let details = [text.to_owned()];
        let row = row(Some(&tile(&look, 28.0, mtm)), title, &details, None, mtm);
        (card(&[row], mtm), 20.0)
    }

    fn target(&self, target: Target) -> isize {
        let mut targets = self.ivars().targets.borrow_mut();
        targets.push(target);
        targets.len() as isize - 1
    }

    fn open(&self, row: Retained<NSView>, title: &str, page: Page) -> Retained<NSView> {
        let tag = self.target(Target::Open(page));
        pressable(row, title, self, sel!(openRow:), tag, self.mtm())
    }

    fn privacy_page(&self, apps: &[App]) -> Vec<(Retained<NSView>, f64)> {
        let mtm = self.mtm();
        let mut views = self.header(
            &Section::Privacy.look(),
            "What the Android apps installed in Aether ask for, by kind of data.",
        );
        views.push(self.effect());
        let counts = Category::app_counts(apps);
        let rows: Vec<_> = Category::ALL
            .into_iter()
            .filter_map(|category| {
                let count = counts[category as usize];
                let value = match count {
                    0 if category == Category::Other => return None,
                    0 => "None".to_owned(),
                    1 => "1 app".to_owned(),
                    count => format!("{count} apps"),
                };
                let look = category.look();
                let line = row(
                    Some(&tile(&look, 24.0, mtm)),
                    look.title,
                    &[],
                    Some(&chevron(&value, mtm)),
                    mtm,
                );
                let title = format!("{}, {value}", look.title);
                Some(self.open(line, &title, Page::Category(category)))
            })
            .collect();
        views.push((card(&rows, mtm), 20.0));
        views.extend(self.unreadable(apps));
        views
    }

    fn display_page(
        &self,
        zoom: Option<u32>,
        shape: Option<WindowShape>,
        graphics: Option<GraphicsEngine>,
    ) -> Vec<(Retained<NSView>, f64)> {
        let mtm = self.mtm();
        let zoom_values = [100u32, 125, 150, 200];
        let active_scale = zoom.map_or("—".to_owned(), |v| format!("{v}%"));
        let active_engine = graphics.unwrap_or(GraphicsEngine::Legacy);
        let preview = display_preview(
            "1080 × 2400 · 420 dpi",
            &active_scale,
            active_engine.label(),
            active_engine == GraphicsEngine::Zephyr,
            mtm,
        );

        let mut sections: Vec<(Retained<NSView>, f64)> = vec![(preview, 18.0)];

        if let Some(current) = zoom {
            let labels: Vec<Retained<NSString>> = zoom_values
                .iter()
                .map(|v| NSString::from_str(&format!("{v}%")))
                .collect();
            let label_array = NSArray::from_retained_slice(&labels);
            // SAFETY: self implements pickSegment: and outlives the control.
            let seg = unsafe {
                NSSegmentedControl::segmentedControlWithLabels_trackingMode_target_action(
                    &label_array,
                    NSSegmentSwitchTracking::SelectOne,
                    Some(self),
                    Some(sel!(pickSegment:)),
                    mtm,
                )
            };
            let selected = zoom_values
                .iter()
                .position(|&v| v == current)
                .unwrap_or(0) as isize;
            seg.setSelectedSegment(selected);
            seg.setTag(self.target(Target::ZoomControl));
            seg.setAccessibilityLabel(Some(&NSString::from_str("Display scale")));
            size(&seg, 232.0, 26.0);
            let scale_row = row(
                None,
                "Scale",
                &[format!("Larger Text ←  {current}%  → More Space")],
                Some(&seg),
                mtm,
            );
            sections.push((self.text("Resolution & Scale", 13.0), 6.0));
            sections.push((card(&[scale_row], mtm), 18.0));
        } else {
            sections.push((
                self.text("Display zoom is unavailable with this version of the CLI.", 13.0),
                12.0,
            ));
        }

        if let Some(current) = shape {
            let labels = NSArray::from_retained_slice(
                &WindowShape::ALL.map(|shape| NSString::from_str(shape.as_str())),
            );
            // SAFETY: self implements pickSegment: and outlives the control.
            let seg = unsafe {
                NSSegmentedControl::segmentedControlWithLabels_trackingMode_target_action(
                    &labels,
                    NSSegmentSwitchTracking::SelectOne,
                    Some(self),
                    Some(sel!(pickSegment:)),
                    mtm,
                )
            };
            let selected = WindowShape::ALL.iter().position(|&one| one == current);
            seg.setSelectedSegment(selected.unwrap_or(0) as isize);
            seg.setTag(self.target(Target::ShapeControl));
            seg.setAccessibilityLabel(Some(&NSString::from_str("Window shape")));
            size(&seg, 152.0, 26.0);
            let shape_row = row(
                None,
                "New windows",
                &["An app keeps the size you leave it in. Apps made only for portrait open tall."
                    .to_owned()],
                Some(&seg),
                mtm,
            );
            sections.push((self.text("Window", 13.0), 6.0));
            sections.push((card(&[shape_row], mtm), 18.0));
        }

        let engine_look = Look {
            title: "",
            symbol: "display.2",
            color: if active_engine == GraphicsEngine::Zephyr {
                0x2856D6
            } else {
                0x8E8E93
            },
        };
        let engine_detail = match graphics {
            Some(GraphicsEngine::Zephyr) => {
                "Zephyr ativo: orçamento QGK sob pressão e liberação imediata de buffers grandes em angle_display (zero-copy IOSurface nas próximas etapas)."
            }
            Some(GraphicsEngine::Legacy) => {
                "Legacy (padrão): pipeline ANGLE Metal pbuffer + apresentador Swift estável para comparação A/B."
            }
            None => "Graphics engine selection is unavailable with this version of the CLI.",
        };
        let engine_control: Option<Retained<NSView>> = graphics.map(|current| {
            let labels = NSArray::from_retained_slice(&[
                NSString::from_str("Legacy"),
                NSString::from_str("Zephyr"),
            ]);
            // SAFETY: self implements pickSegment: and outlives the control.
            let seg = unsafe {
                NSSegmentedControl::segmentedControlWithLabels_trackingMode_target_action(
                    &labels,
                    NSSegmentSwitchTracking::SelectOne,
                    Some(self),
                    Some(sel!(pickSegment:)),
                    mtm,
                )
            };
            seg.setSelectedSegment(if current == GraphicsEngine::Zephyr {
                1
            } else {
                0
            });
            seg.setTag(self.target(Target::GraphicsControl));
            seg.setAccessibilityLabel(Some(&NSString::from_str("Graphics engine")));
            size(&seg, 152.0, 26.0);
            Retained::into_super(Retained::into_super(seg))
        });
        let engine_row = row(
            Some(&tile(&engine_look, 24.0, mtm)),
            "Graphics Engine",
            &[engine_detail.to_owned()],
            engine_control.as_deref(),
            mtm,
        );
        sections.push((self.text("Graphics", 13.0), 6.0));
        sections.push((card(&[engine_row], mtm), 10.0));
        sections.push((
            self.text(
                "Reopen running Android apps to apply Display changes.",
                11.0,
            ),
            0.0,
        ));
        sections
    }

    fn pick_display_segment(&self, sender: &NSSegmentedControl) {
        let selected = sender.selectedSegment();
        let job = match self.ivars().targets.borrow().get(sender.tag() as usize) {
            Some(Target::ZoomControl) => {
                let values = [100u32, 125, 150, 200];
                let Some(&value) = values.get(selected as usize) else {
                    return;
                };
                Job::SetZoom(value)
            }
            Some(Target::ShapeControl) => {
                let Some(&shape) = WindowShape::ALL.get(selected as usize) else {
                    return;
                };
                Job::SetShape(shape)
            }
            Some(Target::GraphicsControl) => {
                let engine = match selected {
                    0 => GraphicsEngine::Legacy,
                    1 => GraphicsEngine::Zephyr,
                    _ => return,
                };
                Job::SetGraphics(engine)
            }
            _ => return,
        };
        sender.setEnabled(false);
        self.request(job);
    }

    fn microg_page(&self, enabled: Option<bool>) -> Vec<(Retained<NSView>, f64)> {
        let mut views = self.header(
            &Section::Microg.look(),
            "Deixa os apps usarem o microG oficial no lugar dos serviços do Google.",
        );
        views.push(match enabled {
            Some(enabled) => (self.microg_card(enabled), 20.0),
            None => (
                self.text("Aether could not read the state of this option.", 13.0),
                20.0,
            ),
        });
        let warning = paragraph(MICROG_WARNING, 13.0, 560.0, false, self.mtm());
        views.push((Retained::into_super(Retained::into_super(warning)), 0.0));
        views
    }

    fn microg_card(&self, enabled: bool) -> Retained<NSView> {
        let mtm = self.mtm();
        let look = Look {
            title: "",
            symbol: "checkmark.shield.fill",
            color: if enabled { 0xFF9500 } else { 0x8E8E93 },
        };
        let (status, button_title) = if enabled {
            (
                "Ativada (ADR 104): apps confiam no microG oficial (com.google.android.gms) e no microG Companion oficial (com.android.vending).",
                "Desativar",
            )
        } else {
            (
                "Desativada por padrão (recomendado). Só se aplica ao microG oficial verificado pela assinatura real.",
                "Ativar…",
            )
        };
        let button = self.button(
            button_title,
            "Compatibilidade de assinatura do microG",
            Some(Target::SetMicrog(!enabled)),
        );
        let details = [status.to_owned()];
        let line = row(
            Some(&tile(&look, 24.0, mtm)),
            "Compatibilidade de assinatura (microG)",
            &details,
            Some(&button),
            mtm,
        );
        card(&[line], mtm)
    }

    fn accounts_page(
        &self,
        accounts: &Result<Vec<Account>, String>,
        apps: &[App],
    ) -> Vec<(Retained<NSView>, f64)> {
        let mtm = self.mtm();
        let mut views = self.header(
            &Section::Accounts.look(),
            "Android accounts stored locally in Aether. Passwords and tokens are encrypted at rest and never shown here.",
        );
        let accounts = match accounts {
            Ok(accounts) => accounts,
            Err(error) => {
                let failed = format!("Aether could not read the accounts: {error}");
                views.push((self.text(&failed, 13.0), 0.0));
                return views;
            }
        };
        let cards = accounts.iter().map(|account| {
            // Share this card's key through the confirmation and worker queue.
            // A later catalog can reorder or replace an account with this name.
            let identity = Arc::new(AccountIdentity {
                account_type: account.account_type.clone(),
                name: account.name.clone(),
            });
                let button = self.button(
                    "Remove…",
                    &format!("Remove account {}", account.name),
                Some(Target::RemoveAccount(Arc::clone(&identity))),
                );
                let details = [format!("{} · {}", account.account_type, account.owner)];
                let mut rows = vec![row(None, &account.name, &details, Some(&button), mtm)];
                rows.extend(account.allowed.iter().map(|package| {
                    let app = apps.iter().find(|app| app.package == *package);
                    let name = app.map_or(&**package, App::name);
                    let button = self.button(
                        "Remove Access…",
                        &format!("Remove access of {name} to {}", account.name),
                        Some(Target::RevokeAccount {
                            account: Arc::clone(&identity),
                            package: package.clone(),
                        }),
                    );
                    row(
                        Some(&picture(app.and_then(|app| app.icon.as_deref()), 28.0, mtm)),
                        name,
                        &["Can sign in with this account".to_owned()],
                        Some(&button),
                        mtm,
                    )
                }));
                (card(&rows, mtm), 14.0)
            });
        views.extend(cards);
        if accounts.is_empty() {
            views.push((
                self.text("No Android account is registered on this Mac yet.", 13.0),
                0.0,
            ));
        }
        views
    }

    /// An app that could not be examined is not one that asks for nothing.
    fn unreadable(&self, apps: &[App]) -> Option<(Retained<NSView>, f64)> {
        let rows: Vec<_> = apps
            .iter()
            .filter_map(|app| {
                let error = app.permissions.as_ref().err()?;
                Some(row(
                    Some(&picture(app.icon.as_deref(), 28.0, self.mtm())),
                    app.name(),
                    &[format!("Permissions unavailable: {error}")],
                    None,
                    self.mtm(),
                ))
            })
            .collect();
        (!rows.is_empty()).then(|| (card(&rows, self.mtm()), 0.0))
    }

    fn category_page(&self, category: Category, apps: &[App]) -> Vec<(Retained<NSView>, f64)> {
        let mtm = self.mtm();
        let description = format!(
            "Android apps that ask to {}. Choose what each app can do.",
            category.purpose()
        );
        let mut views = self.header(&category.look(), &description);
        let rows: Vec<_> = apps
            .iter()
            .filter_map(|app| {
                let choice = app.choice(category)?;
                Some(row(
                    Some(&picture(app.icon.as_deref(), 28.0, mtm)),
                    app.name(),
                    &app.details(category),
                    Some(&self.menu(app, category, choice)),
                    mtm,
                ))
            })
            .collect();
        if rows.is_empty() {
            views.push((self.text("No installed app asks for this.", 13.0), 20.0));
        } else {
            views.push(self.effect());
            views.push((card(&rows, mtm), 20.0));
        }
        let unset = row(
            None,
            "When an app is not set",
            &[category.unset().into()],
            None,
            mtm,
        );
        views.push((card(&[unset], mtm), 20.0));
        views.extend(self.unreadable(apps));
        views
    }

    fn menu(&self, app: &App, category: Category, choice: Choice) -> Retained<NSView> {
        let mtm = self.mtm();
        let button = NSPopUpButton::initWithFrame_pullsDown(
            NSPopUpButton::alloc(mtm),
            frame(130.0, 24.0),
            false,
        );
        button.setBordered(false);
        button.setAutoenablesItems(false);
        let add = |title: &str, tag: isize, enabled: bool| {
            button.addItemWithTitle(&NSString::from_str(title));
            if let Some(item) = button.lastItem() {
                item.setTag(tag);
                item.setEnabled(enabled);
            }
        };
        if choice == Choice::Mixed {
            add(choice_text(choice, category), DISPLAY_ONLY, false);
        }
        add(choice_text(Choice::Unset, category), UNSET, true);
        add(choice_text(Choice::Allow, category), ALLOW, true);
        if category == Category::Photos {
            add("Limited access (not available yet)", DISPLAY_ONLY, false);
        }
        add(choice_text(Choice::Deny, category), DENY, true);
        button.selectItemWithTag(match choice {
            Choice::Unset => UNSET,
            Choice::Allow => ALLOW,
            Choice::Deny => DENY,
            Choice::Mixed => DISPLAY_ONLY,
        });
        button.setContentTintColor(Some(&NSColor::secondaryLabelColor()));
        button.setAccessibilityLabel(Some(&NSString::from_str(&format!(
            "{} for {}",
            category.look().title,
            app.name()
        ))));
        button.setTag(self.target(Target::Choice {
            package: app.package.clone(),
            category,
        }));
        // SAFETY: the controller implements the action and outlives the button.
        unsafe {
            button.setTarget(Some(self));
            button.setAction(Some(sel!(choose:)));
        }
        size(&button, 130.0, 24.0);
        Retained::into_super(Retained::into_super(Retained::into_super(button)))
    }

    fn record(&self, sender: &NSPopUpButton) {
        let decision = match sender.selectedTag() {
            UNSET => None,
            ALLOW => Some(Decision::Allow),
            DENY => Some(Decision::Deny),
            _ => return,
        };
        let ivars = self.ivars();
        let job = {
            let targets = ivars.targets.borrow();
            let Some(Target::Choice { package, category }) = targets.get(sender.tag() as usize)
            else {
                return;
            };
            let content = ivars.content.borrow();
            let Some(app) = content.app(package) else {
                return;
            };
            Job::Decide {
                package: package.clone(),
                permissions: app.affected(*category, decision),
                decision,
                revokes: app.revokes(*category, decision),
            }
        };
        // The page is drawn again from what the CLI reads back, never from
        // what was asked.
        sender.setEnabled(false);
        self.request(job);
    }

    fn button(&self, title: &str, name: &str, target: Option<Target>) -> Retained<NSView> {
        // SAFETY: the controller implements the action and outlives the button.
        let button = unsafe {
            NSButton::buttonWithTitle_target_action(
                &NSString::from_str(title),
                Some(self),
                Some(sel!(act:)),
                self.mtm(),
            )
        };
        button.setAccessibilityLabel(Some(&NSString::from_str(name)));
        button.setEnabled(target.is_some());
        if let Some(target) = target {
            button.setTag(self.target(target));
        }
        Retained::into_super(Retained::into_super(button))
    }

    fn perform(&self, sender: &NSButton) {
        let targets = self.ivars().targets.borrow();
        match targets.get(sender.tag() as usize) {
            Some(Target::Profile(package, action)) => {
                let ivars = self.ivars();
                // Tags and the observation belong to this page. A redraw
                // rebuilds the tag table, so release the borrow before show.
                if !matches!(ivars.history.borrow().current(), Page::App(p) if p == package) {
                    return;
                }
                let request = ivars.profile.borrow_mut().begin(package, *action);
                drop(targets);
                if let Some(request) = request {
                    if let Err(mpsc::SendError(Job::Profile(failed))) =
                        ivars.jobs.send(Job::Profile(request))
                    {
                        ivars.profile.borrow_mut().finish(&failed, Err(()));
                    }
                    self.show();
                }
            }
            Some(Target::Launch(path)) => {
                let url = NSURL::fileURLWithPath(&NSString::from_str(path));
                if !NSWorkspace::sharedWorkspace().openURL(&url) {
                    self.refused("The app did not open", path);
                }
            }
            Some(Target::Stop(package)) => {
                sender.setEnabled(false);
                self.request(Job::Stop(package.clone()));
            }
            Some(Target::ResetWindow(package)) => {
                sender.setEnabled(false);
                self.request(Job::ResetWindow(package.clone()));
            }
            Some(Target::Lose { loss, package }) => self.request(Job::Preview {
                loss: *loss,
                package: package.clone(),
            }),
            Some(Target::ResetEnvironment(environment)) => {
                let name = environment.name.clone();
                self.ask(
                    &format!("Delete the environment “{name}”?"),
                    &format!(
                        "The data of every app in it is deleted: {}. Installed apps are not touched. This cannot be undone.",
                        usage_text(environment.usage)
                    ),
                    ("Delete", "Cancel"),
                    Job::ResetEnvironment(name),
                );
            }
            Some(Target::RemoveAccount(account)) => {
                let account_type = account.account_type.clone();
                let name = account.name.clone();
                self.ask(
                    &format!("Remove the account “{name}”?"),
                    &format!(
                        "The account ({account_type}) and its encrypted credentials will be removed from Aether. This cannot be undone."
                    ),
                    ("Remove", "Cancel"),
                    Job::RemoveAccount { account_type, name },
                );
            }
            Some(Target::RevokeAccount { account, package }) => {
                let content = self.ivars().content.borrow();
                let app = content.app(package).map_or(&**package, App::name);
                self.ask(
                    &format!("Remove the access of “{app}” to “{}”?", account.name),
                    "The app asks you again the next time it wants to sign in with this account. The account stays in Aether.",
                    ("Remove Access", "Cancel"),
                    Job::RevokeAccount {
                        account: Arc::clone(account),
                        package: package.clone(),
                    },
                );
            }
            Some(Target::SetMicrog(true)) => {
                self.ask(
                    "Ativar compatibilidade de assinatura para o microG?",
                    MICROG_WARNING,
                    ("Ativar mesmo assim", "Cancelar"),
                    Job::SetMicrog(true),
                );
            }
            Some(Target::SetMicrog(false)) => {
                self.request(Job::SetMicrog(false));
            }
            _ => (),
        }
    }

    /// Return never confirms. Escape cancels.
    fn ask(&self, question: &str, details: &str, (verb, leave): (&str, &str), job: Job) {
        let alert = NSAlert::new(self.mtm());
        alert.setAlertStyle(NSAlertStyle::Warning);
        alert.setMessageText(&NSString::from_str(question));
        alert.setInformativeText(&NSString::from_str(details));
        let confirm = alert.addButtonWithTitle(&NSString::from_str(verb));
        confirm.setHasDestructiveAction(true);
        confirm.setKeyEquivalent(ns_string!(""));
        let leave = alert.addButtonWithTitle(&NSString::from_str(leave));
        leave.setKeyEquivalent(ns_string!("\u{1b}"));
        let jobs = self.ivars().jobs.clone();
        let job = Cell::new(Some(job));
        let answered = RcBlock::new(move |answer: NSModalResponse| {
            if answer == NSAlertFirstButtonReturn
                && let Some(job) = job.take()
            {
                let _ = jobs.send(job);
            }
        });
        alert.beginSheetModalForWindow_completionHandler(&self.parts().window, Some(&answered));
    }

    fn refused(&self, what: &str, why: &str) {
        let alert = NSAlert::new(self.mtm());
        alert.setMessageText(&NSString::from_str(what));
        alert.setInformativeText(&NSString::from_str(why));
        alert.beginSheetModalForWindow_completionHandler(&self.parts().window, None);
    }

    /// Open or close, clear and uninstall, over what the CLI last answered.
    fn manage(&self, app: &App, installation: &Installation) -> Retained<NSView> {
        let mtm = self.mtm();
        let package = &app.package;
        let run = if installation.open {
            let target = Target::Stop(package.clone());
            let button = self.button("Close App", &format!("Close {}", app.name()), Some(target));
            row(None, "Open now", &[], Some(&button), mtm)
        } else if installation.serving {
            let target = Target::Stop(package.clone());
            let button = self.button("Stop", &format!("Stop {}", app.name()), Some(target));
            let details = "Another app is using it, without a window".into();
            row(
                None,
                "In use by another app",
                &[details],
                Some(&button),
                mtm,
            )
        } else {
            let target = installation
                .launcher
                .clone()
                .filter(|_| installation.complete)
                .map(Target::Launch);
            let last = match installation.opened_at {
                Some(at) => format!("Last opened {}", date_text(at)),
                None => "Never opened".into(),
            };
            let button = self.button("Open", &format!("Open {}", app.name()), target);
            row(None, "Not open", &[last], Some(&button), mtm)
        };
        let lose = |loss: Loss, title: &str, used: Usage, possible: bool| {
            let details = if installation.open {
                "Close the app first".into()
            } else {
                usage_text(used)
            };
            let target = (possible && !installation.open).then(|| Target::Lose {
                loss,
                package: package.clone(),
            });
            let button = self.button(
                &format!("{}…", loss.verb()),
                &format!("{} {}", loss.verb(), app.name()),
                target,
            );
            row(None, title, &[details], Some(&button), mtm)
        };
        let window = installation.window.map(|[width, height]| {
            // An open window leaves its size again when it closes.
            let target = (!installation.open).then(|| Target::ResetWindow(package.clone()));
            let name = format!("Reset the window size of {}", app.name());
            let button = self.button("Reset", &name, target);
            let details = format!("Opens at {width} × {height}, as you left it");
            row(None, "Window size", &[details], Some(&button), mtm)
        });
        let mut rows = vec![
            run,
            lose(
                Loss::ClearData,
                "App data",
                installation.data,
                installation.complete && installation.data.files > 0,
            ),
            lose(Loss::Uninstall, "App", installation.app, true),
        ];
        rows.extend(window);
        card(&rows, mtm)
    }

    fn developer_page(&self, environments: &[Environment]) -> Vec<(Retained<NSView>, f64)> {
        let mtm = self.mtm();
        let mut views = self.header(
            &Section::Developer.look(),
            "Development environments keep app data apart from the installed apps.",
        );
        let engine = row(
            None,
            "App engine",
            &["QuickCore, the only engine that opens installed apps. SystemServer and Hybrid open only the test apps of Aether, with “aether run”.".to_owned()],
            None,
            mtm,
        );
        views.push((card(&[engine], mtm), 20.0));
        let rows: Vec<_> = environments
            .iter()
            .map(|environment| {
                let button = self.button(
                    "Delete…",
                    &format!("Delete the environment {}", environment.name),
                    Some(Target::ResetEnvironment(environment.clone())),
                );
                row(
                    None,
                    &environment.name,
                    &[usage_text(environment.usage)],
                    Some(&button),
                    mtm,
                )
            })
            .collect();
        views.push(if rows.is_empty() {
            (
                self.text(
                    "No environment exists. “aether run --env <name>” creates one.",
                    13.0,
                ),
                20.0,
            )
        } else {
            (card(&rows, mtm), 20.0)
        });
        views.push((
            self.text(
                "There is no developer mode to switch on. Installed apps always open with the full checks. Automation runs only where policy.json allows it, and “aether policy” explains each answer. Debugging tools are not available yet.",
                11.0,
            ),
            0.0,
        ));
        views
    }

    fn apps_page(&self, apps: &[App]) -> Vec<(Retained<NSView>, f64)> {
        let mtm = self.mtm();
        let mut views = self.header(
            &Section::Apps.look(),
            "Android apps installed on this Mac with Aether.",
        );
        let rows: Vec<_> = apps
            .iter()
            .map(|app| {
                let line = row(
                    Some(&picture(app.icon.as_deref(), 28.0, mtm)),
                    app.name(),
                    std::slice::from_ref(&app.package),
                    Some(&chevron(app.version.as_deref().unwrap_or(""), mtm)),
                    mtm,
                );
                self.open(line, app.name(), Page::App(app.package.clone()))
            })
            .collect();
        views.push(if rows.is_empty() {
            (self.text("No app is installed.", 13.0), 0.0)
        } else {
            (card(&rows, mtm), 0.0)
        });
        views
    }

    fn profile_card(&self, app: &App) -> Retained<NSView> {
        use ProfileAction::*;
        let mtm = self.mtm();
        let panel = self.ivars().profile.borrow();
        let mut rows = Vec::new();
        for (action, title, button, detail) in [
            (Status, "Next launch profile", "Check", panel.description()),
            (
                Aggregate,
                "Aggregate profile",
                "Arm",
                "Collect totals on the next launch.",
            ),
            (
                Detailed,
                "Detailed profile",
                "Arm",
                "Collect more detail on the next launch with additional overhead.",
            ),
            (
                Cancel,
                "Scheduled profile",
                "Cancel",
                "Leave the current session unchanged.",
            ),
        ] {
            let enabled = panel.permits(action);
            if !enabled && action != Status {
                continue;
            }
            let button = self.button(
                button,
                &format!("{button} {title} for {}", app.name()),
                enabled.then(|| Target::Profile(app.package.clone(), action)),
            );
            rows.push(row(None, title, &[detail.to_owned()], Some(&button), mtm));
        }
        card(&rows, mtm)
    }

    fn app_page(&self, app: &App) -> Vec<(Retained<NSView>, f64)> {
        let mtm = self.mtm();
        let title = label(app.name(), 15.0, true, Tone::Primary, mtm);
        let mut views = vec![
            (picture(app.icon.as_deref(), 64.0, mtm), 10.0),
            (Retained::into_super(Retained::into_super(title)), 4.0),
            (self.text(&app.package, 12.0), 20.0),
        ];
        if let Some(installation) = &app.installation {
            if !installation.complete {
                let text =
                    "This installation is not complete. Uninstall it, or install the app again.";
                views.push((self.text(text, 12.0), 12.0));
            }
            views.push((self.manage(app, installation), 20.0));
            if installation.complete {
                views.push((self.profile_card(app), 20.0));
            }
        }
        match &app.permissions {
            Err(error) => views.push((
                self.text(&format!("Permissions unavailable: {error}"), 12.0),
                20.0,
            )),
            Ok(permissions) if permissions.is_empty() => views.push((
                self.text("This app does not ask for any permission.", 12.0),
                20.0,
            )),
            Ok(_) => {
                let rows: Vec<_> = app
                    .categories()
                    .into_iter()
                    .filter_map(|category| {
                        Some(row(
                            Some(&tile(&category.look(), 24.0, mtm)),
                            category.look().title,
                            &app.details(category),
                            Some(&self.menu(app, category, app.choice(category)?)),
                            mtm,
                        ))
                    })
                    .collect();
                views.push(self.effect());
                views.push((card(&rows, mtm), 20.0));
            }
        }
        let facts = [
            ("Version", app.version.clone()),
            (
                "Built for",
                app.target_sdk
                    .as_ref()
                    .map(|sdk| format!("Android API {sdk}")),
            ),
            ("App package", app.apk_size.map(size_text)),
            (
                "Installed",
                app.installation
                    .as_ref()
                    .and_then(|i| i.installed_at)
                    .map(date_text),
            ),
            (
                "Signed by",
                app.installation
                    .as_ref()
                    .filter(|i| !i.signers.is_empty())
                    .map(|i| {
                        let short = |s: &String| s.chars().take(16).collect::<String>();
                        i.signers.iter().map(short).collect::<Vec<_>>().join(", ")
                    }),
            ),
        ];
        views.push((self.facts(facts), 0.0));
        views
    }

    fn facts<const N: usize>(&self, facts: [(&str, Option<String>); N]) -> Retained<NSView> {
        let mtm = self.mtm();
        let rows: Vec<_> = facts
            .into_iter()
            .map(|(name, value)| {
                let value = value.as_deref().unwrap_or("Unknown");
                let value = label(value, 13.0, false, Tone::Secondary, mtm);
                value.setSelectable(true);
                row(None, name, &[], Some(&value), mtm)
            })
            .collect();
        card(&rows, mtm)
    }

    fn storage_page(&self, apps: &[App]) -> Vec<(Retained<NSView>, f64)> {
        let mtm = self.mtm();
        let mut apps: Vec<_> = apps.iter().collect();
        let parts = |app: &App| {
            app.installation
                .as_ref()
                .map(|i| (i.app.bytes, i.data.bytes))
        };
        let total = |app: &App| parts(app).map(|(app, data)| app + data);
        apps.sort_by_key(|app| std::cmp::Reverse(total(app)));
        let all: u64 = apps.iter().filter_map(|app| total(app)).sum();
        let mut views = self.header(
            &Section::Storage.look(),
            &format!(
                "Installed apps and their data take {} on this Mac.",
                size_text(all)
            ),
        );
        let rows: Vec<_> = apps
            .into_iter()
            .map(|app| {
                let size = total(app).map_or("Unknown".into(), size_text);
                let details: Vec<_> = parts(app)
                    .map(|(app, data)| format!("App {}, data {}", size_text(app), size_text(data)))
                    .into_iter()
                    .collect();
                let line = row(
                    Some(&picture(app.icon.as_deref(), 28.0, mtm)),
                    app.name(),
                    &details,
                    Some(&chevron(&size, mtm)),
                    mtm,
                );
                self.open(line, app.name(), Page::App(app.package.clone()))
            })
            .collect();
        views.push(if rows.is_empty() {
            (self.text("No app is installed.", 13.0), 0.0)
        } else {
            (card(&rows, mtm), 0.0)
        });
        views
    }

    fn about_page(&self, snapshot: &Snapshot) -> Vec<(Retained<NSView>, f64)> {
        let mtm = self.mtm();
        let title = label("Aether", 15.0, true, Tone::Primary, mtm);
        let mac = NSProcessInfo::processInfo().operatingSystemVersionString();
        let facts = [
            ("Aether", Some(snapshot.version.clone())),
            (
                "Android reference",
                Some("15 (API 35, android-15.0.0_r1)".into()),
            ),
            ("macOS", Some(mac.to_string())),
            ("Installed apps", Some(snapshot.apps.len().to_string())),
        ];
        vec![
            (picture(Some(MARK), 64.0, mtm), 10.0),
            (Retained::into_super(Retained::into_super(title)), 4.0),
            (self.text("Runs Android apps on the Mac.", 12.0), 20.0),
            (self.facts(facts), 0.0),
        ]
    }

    fn answered(&self, answer: Answer) {
        match answer {
            Answer::Loaded(result) => {
                self.ivars().profile.borrow_mut().invalidate();
                let content = match result {
                    Ok(snapshot) => Content::Ready(snapshot),
                    Err(error) => Content::Failed(error),
                };
                self.ivars().content.replace(content);
                self.fill_sidebar();
                self.show();
            }
            Answer::Profile(request, result) => {
                let current = self.ivars().profile.borrow_mut().finish(&request, result);
                if current {
                    self.show();
                }
            }
            Answer::Refused { what, why } => self.refused(&what, &why),
            Answer::Revoked(package) => {
                let content = self.ivars().content.borrow();
                let Some(app) = content.app(&package) else {
                    return;
                };
                if !app
                    .installation
                    .as_ref()
                    .is_some_and(|i| i.open || i.serving)
                {
                    return;
                }
                self.ask(
                    &format!("Close “{}” now?", app.name()),
                    "It is open and keeps the access it already had until it closes. Anything not saved in it may be lost.",
                    ("Close App", "Later"),
                    Job::Stop(package.clone()),
                );
            }
            Answer::Preview {
                loss,
                package,
                preview,
            } => {
                let content = self.ivars().content.borrow();
                let name = content.app(&package).map_or(&*package, App::name);
                if preview.open {
                    return self.refused(&format!("{name} is open"), "Close the app first.");
                }
                let data = usage_text(preview.data);
                let (question, details) = match loss {
                    Loss::Uninstall => (
                        format!("Uninstall “{name}”?"),
                        format!(
                            "The app and its data are deleted: {data} of data. This cannot be undone."
                        ),
                    ),
                    Loss::ClearData => (
                        format!("Clear the data of “{name}”?"),
                        format!(
                            "Its files, settings and accounts are deleted: {data}. The app stays installed. This cannot be undone."
                        ),
                    ),
                };
                let job = Job::Lose {
                    loss,
                    package: package.clone(),
                };
                self.ask(&question, &details, (loss.verb(), "Cancel"), job);
            }
        }
    }
}

impl Content {
    fn apps(&self) -> &[App] {
        match self {
            Self::Ready(snapshot) => &snapshot.apps,
            _ => &[],
        }
    }

    fn app(&self, package: &str) -> Option<&App> {
        self.apps().iter().find(|app| app.package == package)
    }
}

/// The worker thread. Every change is followed by a fresh reading, also when it
/// was refused, so the window always returns to what is recorded.
fn work(cli: &Cli, jobs: &mpsc::Receiver<Job>) {
    for job in jobs {
        let mut revoked = None;
        let (what, result) = match job {
            Job::Load => ("", Ok(())),
            Job::Profile(request) => {
                let result = cli.profile_next(&request.package, request.action);
                deliver(Answer::Profile(request, result));
                continue;
            }
            Job::Decide {
                package,
                permissions,
                decision,
                revokes,
            } => {
                let saved = cli.decide(&package, &permissions, decision);
                if revokes && saved.is_ok() {
                    revoked = Some(package);
                }
                ("The choice was not saved", saved)
            }
            Job::Preview { loss, package } => match cli.preview(loss, &package) {
                Ok(preview) => {
                    deliver(Answer::Preview {
                        loss,
                        package,
                        preview,
                    });
                    continue;
                }
                Err(why) => ("Nothing was deleted", Err(why)),
            },
            Job::Lose { loss, package } => (
                match loss {
                    Loss::Uninstall => "The app was not uninstalled",
                    Loss::ClearData => "The data was not cleared",
                },
                cli.lose(loss, &package),
            ),
            Job::Stop(package) => ("The app did not close", cli.stop(&package)),
            Job::ResetEnvironment(name) => (
                "The environment was not deleted",
                cli.reset_environment(&name),
            ),
            Job::RemoveAccount { account_type, name } => (
                "The account was not removed",
                cli.remove_account(&account_type, &name),
            ),
            Job::RevokeAccount { account, package } => {
                let taken = cli.revoke_account(&account, &package);
                if taken.is_ok() {
                    revoked = Some(package);
                }
                ("The access was not removed", taken)
            }
            Job::SetZoom(value) => ("Display zoom did not change", cli.set_zoom(value)),
            Job::SetShape(shape) => ("Window shape did not change", cli.set_shape(shape)),
            Job::ResetWindow(package) => {
                ("The window size was not reset", cli.reset_window(&package))
            }
            Job::SetGraphics(engine) => {
                ("Graphics engine did not change", cli.set_graphics(engine))
            }
            Job::SetMicrog(enable) => (
                "microG signature compatibility did not change",
                cli.set_microg(enable),
            ),
        };
        deliver(Answer::Loaded(cli.load()));
        if let Some(package) = revoked {
            deliver(Answer::Revoked(package));
        }
        if let Err(why) = result {
            deliver(Answer::Refused {
                what: what.into(),
                why,
            });
        }
    }
}

fn deliver(answer: Answer) {
    DispatchQueue::main().exec_async(move || {
        CONTROLLER.with(|controller| {
            if let Some(controller) = controller.get() {
                controller.answered(answer);
            }
        });
    });
}

fn menu_bar(mtm: MainThreadMarker) -> Retained<NSMenu> {
    let bar = NSMenu::new(mtm);
    let menu = |title: &str, items: &[(&str, objc2::runtime::Sel, &str)]| {
        let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(title));
        for (title, action, key) in items {
            // SAFETY: standard actions, and those the application delegate
            // implements, resolved through the responder chain.
            unsafe {
                menu.addItemWithTitle_action_keyEquivalent(
                    &NSString::from_str(title),
                    Some(*action),
                    &NSString::from_str(key),
                );
            }
        }
        let item = NSMenuItem::new(mtm);
        item.setSubmenu(Some(&menu));
        bar.addItem(&item);
    };
    menu(
        "Aether Settings",
        &[
            (
                "About Aether Settings",
                sel!(orderFrontStandardAboutPanel:),
                "",
            ),
            ("Hide Aether Settings", sel!(hide:), "h"),
            ("Quit Aether Settings", sel!(terminate:), "q"),
        ],
    );
    menu(
        "Edit",
        &[
            ("Undo", sel!(undo:), "z"),
            ("Cut", sel!(cut:), "x"),
            ("Copy", sel!(copy:), "c"),
            ("Paste", sel!(paste:), "v"),
            ("Select All", sel!(selectAll:), "a"),
            ("Find", sel!(find:), "f"),
        ],
    );
    menu(
        "Go",
        &[
            ("Back", sel!(goBack:), "["),
            ("Forward", sel!(goForward:), "]"),
        ],
    );
    menu(
        "Window",
        &[
            ("Minimize", sel!(performMiniaturize:), "m"),
            ("Close", sel!(performClose:), "w"),
        ],
    );
    bar
}

pub fn run(cli: Cli, page: Option<Page>, mtm: MainThreadMarker) {
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    app.setMainMenu(Some(&menu_bar(mtm)));
    let controller = Controller::new(cli, mtm);
    if let Some(page) = page {
        controller.visit(page);
    }
    app.setDelegate(Some(ProtocolObject::from_ref(&*controller)));
    CONTROLLER.with(|cell| {
        let _ = cell.set(controller);
    });
    app.run();
}
