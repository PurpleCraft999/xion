use xion_interpreter_proc_macros::lib;

#[lib]
mod lang {
    use crate::runtime::RuntimeIoError;

    // use super::*;
    #[native_function]
    fn print(value: Value, mut end: Option<String>, api: &mut Api) -> Result<(), RuntimeError> {
        write!(api.out, "{value}{}", end.get_or_insert("\n".to_string()))
            .map_err(RuntimeIoError)
            .map_err(RuntimeError::IoError)?;
        api.out
            .flush()
            .map_err(|e| RuntimeError::IoError(RuntimeIoError(e)))?;
        Ok(())
    }
    ///calls to_string on input
    #[native_function("str")]
    fn to_str(input: Value) -> String {
        input.to_string()
    }
    #[native_function("int")]
    fn to_int(input: Value) -> Option<int> {
        Some(match input {
            Value::Bool(b) => b as int,
            Value::Int(i) => i,
            Value::Float(f) => f.floor() as int,
            _ => return None,
        })
    }
}
#[lib]
pub mod io {

    use crate::runtime::RuntimeIoError;

    #[native_function]
    pub fn input(api: &mut Api) -> Result<String, RuntimeError> {
        let mut out = String::new();
        match api.input.read_line(&mut out) {
            Ok(_) => (),
            Err(err) => return Err(RuntimeError::IoError(RuntimeIoError(err))),
        }
        Ok(out.trim().to_string())
    }
}

#[lib]
mod time {
    use std::time::{Duration, SystemTime};
    ///returns -1.0 if system time is before unix_epoch
    /// returns current time in seconds otherwise
    #[native_function]
    fn time() -> float {
        match std::time::SystemTime::now().duration_since(SystemTime::UNIX_EPOCH) {
            Ok(t) => t.as_secs_f64(),
            Err(s) => {
                log::error!(
                    "system time is behind the unix epoch by {} seconds",
                    s.duration().as_secs()
                );

                -1f64
            }
        }
    }
    /// returns 0 if slept
    ///
    /// returns 1 if time was negative
    ///
    /// sleeps for said amount of seconds
    #[native_function]
    fn sleep(time: float) -> int {
        if time < 0.0 {
            1
        } else {
            std::thread::sleep(Duration::from_secs_f64(time));
            0
        }
    }
}

#[lib]
mod math {

    #[native_function]
    fn floor(n: float) -> int {
        n.floor() as int
    }
    #[native_function("abs")]
    fn absf(n: float) -> float {
        n.abs()
    }
    // #[native_function("abs")]
    // fn absi(n:int)->int{
    //     n.abs()
    // }
}

macro_rules! lib {
    ( $($name:expr=>$mod_name:ident),+ $(,)?) => {
        use crate::{scope::ScopeManager,runtime::RuntimeError};
        pub fn add_std_lib(manager:&mut ScopeManager,name:&str)->Result<(),RuntimeError>{
            let functions = match name{
                $($name=>$mod_name::get_std_lib_fn()),+,
                _=>return Err(RuntimeError::DoesNotExist(format!("library {name}")))


            };
            for (name,func) in functions{
                manager.get_current_scope_mut().add_native_function(&name,func)?;
            }

            Ok(())
        }
        //matches! didnt work
        pub fn is_std_lib(name:&str)->bool{
            match name{
                $($name)|+ => true,
                _=>false
            }
        }
    };
}

lib!("lang"=>lang,"io"=>io,"time"=>time,"math"=>math);
