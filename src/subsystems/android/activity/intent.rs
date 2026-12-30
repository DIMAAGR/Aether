//! ActivityStarter policy on the shared Android Intent.
pub(super) use crate::android::intent::Intent;
use std::io::{self, ErrorKind};

impl Intent {
    // NEW_DOCUMENT reuses this bit. ActivityRecord.finishIfPossible
    // propagates just this flag to the Activity immediately above.
    const CLEAR_WHEN_TASK_RESET: i32 = 0x0008_0000;

    pub(super) fn inherit_reset(&mut self, finishing: &Self) {
        self.flags |= finishing.flags & Self::CLEAR_WHEN_TASK_RESET;
    }

    /// Delivered intent for the visual shell's explicit NEW_TASK | NEW_DOCUMENT
    /// request. ActivityStarter applies document policy before scheduling.
    pub(crate) fn launcher(
        info: &crate::android::package::parcel_info::ActivityInfo,
    ) -> io::Result<Self> {
        use crate::android::package::{ACTION_MAIN, CATEGORY_LAUNCHER};
        use crate::core::constants::android::activity::NEW_TASK;
        const MULTIPLE_TASK: i32 = 0x0800_0000;
        const NEW_DOCUMENT: i32 = Intent::CLEAR_WHEN_TASK_RESET;
        let component = &info.component;
        if !component.enabled || !component.exported {
            return Err(io::Error::from(ErrorKind::Unsupported));
        }
        let package = component
            .item
            .package_name
            .as_deref()
            .ok_or(ErrorKind::InvalidData)?;
        let class = component
            .item
            .name
            .as_deref()
            .ok_or(ErrorKind::InvalidData)?;
        if package.is_empty()
            || class.is_empty()
            // ActivityThread resolves the target class. The explicit
            // component delivered in the intent remains the exported alias.
            || info.target_activity.as_ref().is_some_and(|target| target.is_empty() || target == class)
            || component.application.item.package_name.as_deref() != Some(package)
        {
            return Err(ErrorKind::InvalidData.into());
        }
        // ActivityStarter.adjustLaunchFlagsToDocumentMode: singleTask and
        // singleInstance win over NEW_DOCUMENT on this first launch into an
        // empty session.
        let flags = match (info.launch_mode, info.document_launch_mode) {
            (2 | 3, 0..=3) => NEW_TASK,
            // singleTop only matters with a live instance on top.
            (0 | 1, 0 | 1) => NEW_TASK | NEW_DOCUMENT,
            (0 | 1, 2) => NEW_TASK | NEW_DOCUMENT | MULTIPLE_TASK,
            (0 | 1, 3) => NEW_TASK,
            _ => return Err(io::Error::from(ErrorKind::Unsupported)),
        };
        Ok(Self {
            action: Some(ACTION_MAIN.into()),
            component: Some((package.into(), class.into())),
            categories: vec![CATEGORY_LAUNCHER.into()],
            flags,
            content_user_hint: -2, // UserHandle.USER_CURRENT
            ..Self::default()
        })
    }
}
