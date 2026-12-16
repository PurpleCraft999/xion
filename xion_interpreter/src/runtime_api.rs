#[cfg(test)]
use std::io::Cursor;
use std::io::Read;
use std::io::Write;

pub struct RuntimeApi<W: Write, R: Read> {
    pub out: W,
    pub input: R,
}
impl<W: Write, R: Read> RuntimeApi<W, R> {
    pub fn new(out_stream: W, input_stream: R) -> Self {
        Self {
            out: out_stream,
            input: input_stream,
        }
    }
}
impl Default for Api {
    fn default() -> Self {
        Self::new(api_out_default(), api_in_default())
    }
}


#[cfg(test)]
pub fn api_out_default() -> Vec<u8> {
    Vec::new()
}
#[cfg(not(test))]
pub fn api_out_default() -> std::io::Stdout {
    std::io::stdout()
}
#[cfg(test)]
pub fn api_in_default() -> Cursor<Vec<u8>> {
    std::io::Cursor::new(Vec::new())
}
#[cfg(not(test))]
pub fn api_in_default() -> std::io::Stdin {
    std::io::stdin()
}

#[cfg(not(test))]
pub type Api = RuntimeApi<std::io::Stdout, std::io::Stdin>;

#[cfg(test)]
pub type Api = RuntimeApi<Vec<u8>, Cursor<Vec<u8>>>;
