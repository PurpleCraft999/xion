pub mod ast;
pub mod class;
pub mod functions;
pub mod group;
pub mod lexer;
pub mod runtime;
pub mod scope;
pub mod value;
pub mod variable;
mod xion_std;
pub use value::Value;

use crate::ast::Ast;
#[cfg(test)]
mod test_log {
    use std::sync::Once;

    static LOGGER: Once = Once::new();

    pub fn init_logger() {
        LOGGER.call_once(|| {
            simple_logger::SimpleLogger::new()
                .init()
                .expect("this can only be called once")
        });
    }
}

pub fn lex_and_build_ast(code: &str) -> Result<Ast, LexAndAstError> {
    #[cfg(test)]
    {
        test_log::init_logger();
    }

    let lexer = lexer::Lexer::new(code);
    let lexed = lexer.lex().map_err(LexAndAstError::Lex)?;
    log::debug!("lexed: {:?}", lexed);
    let ast = ast::AstBuilder::new(lexed);
    ast.build().map_err(LexAndAstError::Ast)
}
#[derive(Debug, PartialEq)]
pub enum LexAndAstError {
    Lex(lexer::LexerError),
    Ast(ast::AstError),
}
