//! Códigos de saída da CLI e do runner em processo filho.
//!
//! Os mesmos valores valem para o filho, que relata a classe da falha, e
//! para o pai, que repassa esses códigos e acrescenta os de supervisão.

use aether::FailureClass;

pub(super) const OK: i32 = 0;
pub(super) const USAGE: i32 = 2;
pub(super) const REJECTED: i32 = 3;
pub(super) const HOST: i32 = 4;
pub(super) const CHILD_FAILED: i32 = 5;
pub(super) const TIMEOUT: i32 = 6;
pub(super) const INDETERMINATE: i32 = 7;

pub(super) fn for_failure(class: FailureClass) -> i32 {
    match class {
        FailureClass::Rejected => REJECTED,
        FailureClass::Host => HOST,
    }
}
