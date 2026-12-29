//! The boundary between a VM manager and the concrete VM runtime.

mod nine_p_share;
mod vm;

pub use nine_p_share::NinePShare;
pub use vm::{
    ForwardHandle, PortForward, RunningVm, UefiFirmware, VerifyResult, Vm, VmAccel, VmArch,
    VmConfig, VmError, VmLogin,
};
