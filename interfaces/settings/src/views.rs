//! AppKit building blocks. Everything here is plain layout: no state, no
//! knowledge of Aether.
use crate::model::Look;
use block2::RcBlock;
use objc2::{
    AnyThread, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, Sel},
};
use objc2_app_kit::*;
use objc2_foundation::{
    NSArray, NSData, NSEdgeInsets, NSPoint, NSRect, NSSize, NSString, ns_string,
};
use std::ptr::NonNull;

/// Brand indigo of the design, for the selection.
const INDIGO: u32 = 0x4039BB;
pub const PAGE_WIDTH: f64 = 600.0;

pub fn rgb(hex: u32) -> Retained<NSColor> {
    let part = |shift: u32| f64::from((hex >> shift) & 0xff) / 255.0;
    NSColor::colorWithSRGBRed_green_blue_alpha(part(16), part(8), part(0), 1.0)
}

/// A color that follows the appearance of the view it is drawn in.
fn adaptive(light: u32, dark: u32) -> Retained<NSColor> {
    let provider = RcBlock::new(move |appearance: NonNull<NSAppearance>| {
        // SAFETY: AppKit passes a live appearance for the length of the call.
        let appearance = unsafe { appearance.as_ref() };
        // SAFETY: constant names exported by AppKit.
        let (aqua, dark_aqua) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
        let best =
            appearance.bestMatchFromAppearancesWithNames(&NSArray::from_slice(&[aqua, dark_aqua]));
        let color = rgb(if best.is_some_and(|name| &*name == dark_aqua) {
            dark
        } else {
            light
        });
        NonNull::new(Retained::autorelease_return(color)).expect("a live color")
    });
    // SAFETY: the block returns an autoreleased color, as the property expects,
    // and captures only two integers.
    unsafe { NSColor::colorWithName_dynamicProvider(None, &provider) }
}

pub fn page_color() -> Retained<NSColor> {
    adaptive(0xF7F7F7, 0x1E1E1F)
}

fn card_color() -> Retained<NSColor> {
    adaptive(0xFFFFFF, 0x29292B)
}

fn line_color() -> Retained<NSColor> {
    adaptive(0xE9E9EA, 0x3A3A3C)
}

define_class!(
    // SAFETY: NSView allows subclassing and only `isFlipped` changes.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    pub struct Flipped;

    impl Flipped {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

impl Flipped {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        // SAFETY: NSView's designated initializer with an empty frame.
        unsafe { msg_send![Self::alloc(mtm), init] }
    }
}

define_class!(
    // SAFETY: NSTableRowView documents overriding both methods.
    #[unsafe(super(NSTableRowView))]
    #[thread_kind = MainThreadOnly]
    pub struct SidebarRow;

    impl SidebarRow {
        /// The selection keeps the color of the design without key focus too.
        #[unsafe(method(isEmphasized))]
        fn is_emphasized(&self) -> bool {
            true
        }

        #[unsafe(method(drawSelectionInRect:))]
        fn draw_selection(&self, _dirty: NSRect) {
            let mut area = self.bounds();
            area.origin.x += 10.0;
            area.size.width -= 20.0;
            rgb(INDIGO).setFill();
            NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(area, 6.0, 6.0).fill();
        }
    }
);

impl SidebarRow {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        // SAFETY: the inherited initializer with an empty frame.
        unsafe { msg_send![Self::alloc(mtm), init] }
    }
}

pub fn activate(constraints: &[Retained<NSLayoutConstraint>]) {
    NSLayoutConstraint::activateConstraints(&NSArray::from_retained_slice(constraints));
}

/// Add `view` inside `parent`, `x` and `y` away from its edges.
pub fn fill(parent: &NSView, view: &NSView, x: f64, y: f64) {
    view.setTranslatesAutoresizingMaskIntoConstraints(false);
    parent.addSubview(view);
    activate(&[
        view.leadingAnchor()
            .constraintEqualToAnchor_constant(&parent.leadingAnchor(), x),
        view.trailingAnchor()
            .constraintEqualToAnchor_constant(&parent.trailingAnchor(), -x),
        view.topAnchor()
            .constraintEqualToAnchor_constant(&parent.topAnchor(), y),
        view.bottomAnchor()
            .constraintEqualToAnchor_constant(&parent.bottomAnchor(), -y),
    ]);
}

pub fn size(view: &NSView, width: f64, height: f64) {
    view.setTranslatesAutoresizingMaskIntoConstraints(false);
    activate(&[
        view.widthAnchor().constraintEqualToConstant(width),
        view.heightAnchor().constraintEqualToConstant(height),
    ]);
}

#[derive(Clone, Copy)]
pub enum Tone {
    Primary,
    Secondary,
}

pub fn label(
    text: &str,
    points: f64,
    bold: bool,
    tone: Tone,
    mtm: MainThreadMarker,
) -> Retained<NSTextField> {
    let view = NSTextField::labelWithString(&NSString::from_str(text), mtm);
    let font = if bold {
        // SAFETY: a constant weight exported by AppKit.
        NSFont::systemFontOfSize_weight(points, unsafe { NSFontWeightSemibold })
    } else {
        NSFont::systemFontOfSize(points)
    };
    let color = match tone {
        Tone::Primary => NSColor::labelColor(),
        Tone::Secondary => adaptive(0x6E6E73, 0x98989D),
    };
    view.setFont(Some(&font));
    view.setTextColor(Some(&color));
    view
}

/// The same, wrapping at `width`.
pub fn paragraph(
    text: &str,
    points: f64,
    width: f64,
    centered: bool,
    mtm: MainThreadMarker,
) -> Retained<NSTextField> {
    let view = label(text, points, false, Tone::Secondary, mtm);
    view.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
    view.setMaximumNumberOfLines(0);
    view.setPreferredMaxLayoutWidth(width);
    if centered {
        view.setAlignment(NSTextAlignment::Center);
    }
    view
}

pub fn symbol(name: &str, points: f64) -> Option<Retained<NSImage>> {
    let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(name),
        None,
    )?;
    // SAFETY: a constant weight exported by AppKit.
    let weight = unsafe { NSFontWeightMedium };
    image.imageWithSymbolConfiguration(
        &NSImageSymbolConfiguration::configurationWithPointSize_weight(points, weight),
    )
}

/// A white symbol on a rounded color tile, as in System Settings.
pub fn tile(look: &Look, side: f64, mtm: MainThreadMarker) -> Retained<NSView> {
    let tile = plain_box(&rgb(look.color), side * 0.24, mtm);
    size(&tile, side, side);
    if let Some(image) = symbol(look.symbol, side * 0.55) {
        let view = NSImageView::imageViewWithImage(&image, mtm);
        view.setContentTintColor(Some(&NSColor::whiteColor()));
        center(&tile, &view);
    }
    tile.setAccessibilityElement(false);
    Retained::into_super(tile)
}

fn center(parent: &NSView, view: &NSView) {
    view.setTranslatesAutoresizingMaskIntoConstraints(false);
    parent.addSubview(view);
    activate(&[
        view.centerXAnchor()
            .constraintEqualToAnchor(&parent.centerXAnchor()),
        view.centerYAnchor()
            .constraintEqualToAnchor(&parent.centerYAnchor()),
    ]);
}

fn plain_box(color: &NSColor, radius: f64, mtm: MainThreadMarker) -> Retained<NSBox> {
    let view = NSBox::new(mtm);
    view.setBoxType(NSBoxType::Custom);
    view.setTitlePosition(NSTitlePosition::NoTitle);
    view.setBorderWidth(0.0);
    view.setCornerRadius(radius);
    view.setFillColor(color);
    view.setContentViewMargins(NSSize::ZERO);
    view
}

/// An image the APK carried, or a neutral outline when Aether cannot draw it.
pub fn picture(bytes: Option<&[u8]>, side: f64, mtm: MainThreadMarker) -> Retained<NSView> {
    let image = bytes
        .and_then(|bytes| NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(bytes)))
        .filter(|image| image.isValid())
        .or_else(|| symbol("app.dashed", side * 0.8));
    let view = NSImageView::new(mtm);
    view.setImage(image.as_deref());
    view.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
    view.setContentTintColor(Some(&NSColor::secondaryLabelColor()));
    view.setAccessibilityElement(false);
    size(&view, side, side);
    Retained::into_super(Retained::into_super(view))
}

pub fn stack(vertical: bool, spacing: f64, mtm: MainThreadMarker) -> Retained<NSStackView> {
    let view = NSStackView::new(mtm);
    let (orientation, alignment) = if vertical {
        (
            NSUserInterfaceLayoutOrientation::Vertical,
            NSLayoutAttribute::Leading,
        )
    } else {
        (
            NSUserInterfaceLayoutOrientation::Horizontal,
            NSLayoutAttribute::CenterY,
        )
    };
    view.setOrientation(orientation);
    view.setAlignment(alignment);
    view.setSpacing(spacing);
    view
}

/// One line of a card: a picture, a title over optional details, a control.
pub fn row(
    picture: Option<&NSView>,
    title: &str,
    details: &[String],
    control: Option<&NSView>,
    mtm: MainThreadMarker,
) -> Retained<NSView> {
    let line = stack(false, 12.0, mtm);
    line.setEdgeInsets(NSEdgeInsets {
        top: 9.0,
        left: 12.0,
        bottom: 9.0,
        right: 12.0,
    });
    if let Some(picture) = picture {
        line.addArrangedSubview(picture);
    }
    let text = stack(true, 1.0, mtm);
    text.addArrangedSubview(&label(title, 13.0, false, Tone::Primary, mtm));
    for detail in details {
        text.addArrangedSubview(&paragraph(detail, 11.0, 360.0, false, mtm));
    }
    line.addArrangedSubview(&text);
    let spacer = NSView::new(mtm);
    spacer.setContentHuggingPriority_forOrientation(1.0, NSLayoutConstraintOrientation::Horizontal);
    line.addArrangedSubview(&spacer);
    if let Some(control) = control {
        line.addArrangedSubview(control);
    }
    let least = if details.is_empty() { 42.0 } else { 54.0 };
    activate(&[line
        .heightAnchor()
        .constraintGreaterThanOrEqualToConstant(least)]);
    Retained::into_super(line)
}

/// Make a whole row press like a button, for the mouse, keyboard and VoiceOver.
pub fn pressable(
    row: Retained<NSView>,
    title: &str,
    target: &AnyObject,
    action: Sel,
    tag: isize,
    mtm: MainThreadMarker,
) -> Retained<NSView> {
    // SAFETY: the target is the controller, which outlives every page, and
    // implements the action with a sender argument.
    let button = unsafe {
        NSButton::buttonWithTitle_target_action(ns_string!(""), Some(target), Some(action), mtm)
    };
    button.setTransparent(true);
    button.setTag(tag);
    button.setAccessibilityLabel(Some(&NSString::from_str(title)));
    let holder = NSView::new(mtm);
    fill(&holder, &row, 0.0, 0.0);
    fill(&holder, &button, 0.0, 0.0);
    holder
}

pub fn chevron(value: &str, mtm: MainThreadMarker) -> Retained<NSView> {
    let line = stack(false, 8.0, mtm);
    line.addArrangedSubview(&label(value, 13.0, false, Tone::Secondary, mtm));
    if let Some(image) = symbol("chevron.right", 10.0) {
        let view = NSImageView::imageViewWithImage(&image, mtm);
        view.setContentTintColor(Some(&NSColor::tertiaryLabelColor()));
        line.addArrangedSubview(&view);
    }
    Retained::into_super(line)
}

/// A rounded group of rows with hairlines between them.
pub fn card(rows: &[Retained<NSView>], mtm: MainThreadMarker) -> Retained<NSView> {
    let card = plain_box(&card_color(), 10.0, mtm);
    card.setBorderWidth(1.0);
    card.setBorderColor(&line_color());
    let list = stack(true, 0.0, mtm);
    for (index, row) in rows.iter().enumerate() {
        if index > 0 {
            let line = plain_box(&line_color(), 0.0, mtm);
            list.addArrangedSubview(&line);
            activate(&[
                line.heightAnchor().constraintEqualToConstant(1.0),
                line.widthAnchor()
                    .constraintEqualToAnchor(&list.widthAnchor()),
            ]);
        }
        list.addArrangedSubview(row);
        activate(&[row
            .widthAnchor()
            .constraintEqualToAnchor(&list.widthAnchor())]);
    }
    fill(&card, &list, 0.0, 0.0);
    activate(&[card.widthAnchor().constraintEqualToConstant(PAGE_WIDTH)]);
    Retained::into_super(card)
}

/// Rounded display-style preview card modeled after macOS System Settings > Displays.
pub fn display_preview(
    resolution: &str,
    scale_label: &str,
    engine_label: &str,
    zephyr: bool,
    mtm: MainThreadMarker,
) -> Retained<NSView> {
    let outer = plain_box(&card_color(), 10.0, mtm);
    outer.setBorderWidth(1.0);
    outer.setBorderColor(&line_color());

    let content = stack(true, 10.0, mtm);
    content.setAlignment(NSLayoutAttribute::CenterX);
    content.setEdgeInsets(NSEdgeInsets {
        top: 18.0,
        left: 16.0,
        bottom: 16.0,
        right: 16.0,
    });

    // Stylized monitor bezel echoing macOS System Settings > Displays.
    let bezel = plain_box(&rgb(0x1C1C1E), 10.0, mtm);
    bezel.setBorderWidth(1.5);
    bezel.setBorderColor(&adaptive(0xC7C7CC, 0x3A3A3C));
    size(&bezel, 168.0, 106.0);

    let screen_color = if zephyr {
        adaptive(0x2856D6, 0x1D3B9E)
    } else {
        adaptive(0x3B4B5E, 0x25313E)
    };
    let screen = plain_box(&screen_color, 5.0, mtm);
    let badge = stack(true, 2.0, mtm);
    badge.setAlignment(NSLayoutAttribute::CenterX);
    let title = label("Aether Display", 11.0, true, Tone::Primary, mtm);
    title.setTextColor(Some(&NSColor::whiteColor()));
    let mode = label(engine_label, 10.0, false, Tone::Primary, mtm);
    mode.setTextColor(Some(&NSColor::colorWithWhite_alpha(1.0, 0.82)));
    badge.addArrangedSubview(&title);
    badge.addArrangedSubview(&mode);
    center(&screen, &badge);
    fill(&bezel, &screen, 6.0, 6.0);

    let neck = plain_box(&adaptive(0xAEAEB2, 0x48484A), 2.0, mtm);
    size(&neck, 28.0, 10.0);
    let foot = plain_box(&adaptive(0xC7C7CC, 0x636366), 2.0, mtm);
    size(&foot, 64.0, 4.0);

    let monitor = stack(true, 0.0, mtm);
    monitor.setAlignment(NSLayoutAttribute::CenterX);
    monitor.addArrangedSubview(&bezel);
    monitor.addArrangedSubview(&neck);
    monitor.addArrangedSubview(&foot);
    content.addArrangedSubview(&monitor);

    let caption = label(
        &format!("{resolution} · Scale {scale_label} · {engine_label}"),
        12.0,
        false,
        Tone::Secondary,
        mtm,
    );
    content.addArrangedSubview(&caption);

    fill(&outer, &content, 0.0, 0.0);
    activate(&[outer.widthAnchor().constraintEqualToConstant(PAGE_WIDTH)]);
    Retained::into_super(outer)
}

pub fn frame(width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::ZERO, NSSize::new(width, height))
}
