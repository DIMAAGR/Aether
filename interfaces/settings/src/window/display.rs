//! Keep the display controls and their tag decoding together.
use super::*;

/// What `aether display zoom` accepts, in the order of the control.
const ZOOM_LEVELS: [u32; 4] = [100, 125, 150, 200];

impl Controller {
    pub(super) fn display_page(
        &self,
        zoom: Option<u32>,
        shape: Option<WindowShape>,
        graphics: Option<GraphicsEngine>,
    ) -> Vec<(Retained<NSView>, f64)> {
        let mtm = self.mtm();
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
            let labels: Vec<Retained<NSString>> = ZOOM_LEVELS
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
            let selected = ZOOM_LEVELS.iter().position(|&v| v == current).unwrap_or(0) as isize;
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
                self.text(
                    "Display zoom is unavailable with this version of the CLI.",
                    13.0,
                ),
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
                &[
                    "An app keeps the size you leave it in. Apps made only for portrait open tall."
                        .to_owned(),
                ],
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

    pub(super) fn pick_display_segment(&self, sender: &NSSegmentedControl) {
        let selected = sender.selectedSegment();
        let job = match self.ivars().targets.borrow().get(sender.tag() as usize) {
            Some(Target::ZoomControl) => {
                let Some(&value) = ZOOM_LEVELS.get(selected as usize) else {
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
}
