//! What a caller names to declare, evaluate and report usage, without reading any usage file: the
//! binding model, the context it is resolved against, the record it yields and the accounting port.

mod accounting;
mod context;
mod counter_expr;
mod field_eq;
mod field_path;
mod record;
mod section;
mod template;

pub use accounting::UsageAccounting;
pub use context::UsageContext;
pub use counter_expr::CounterExpr;
pub use field_eq::FieldEq;
pub use field_path::FieldPath;
pub use record::ConversationRecord;
pub use section::{
    Aggregate, ChildrenBy, ChildrenSpec, CounterMap, IdentitySpec, JsonlSource, MainMatch,
    MainSpec, NameSpec, RecordSpec, RootMatch, SqliteSource, UsageSection, UsageSource,
    FILE_VARIABLES, MAIN_VARIABLES,
};
pub use template::{PathTemplate, TemplateError};
