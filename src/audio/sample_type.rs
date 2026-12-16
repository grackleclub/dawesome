/// How the device stores each sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SampleType {
    F32,
    I16,
    U16,
    Other,
}
