use xion_interpreter_proc_macros::lib;

#[lib]
mod lang {
    // use super::*;
    #[native_function]
    fn print(value: Value, mut end: Option<String>) {
        print!("{value}{}", end.get_or_insert("\n".to_string()))
    }
    ///calls to_string on input
    #[native_function("str")]
    fn to_str(input: Value) -> String {
        input.to_string()
    }
    #[native_function("int")]
    fn to_int(input: Value) -> Option<i64> {
        Some(match input {
            Value::Bool(b) => b as i64,
            Value::Int(i) => i,
            Value::Float(f) => f.round() as i64,
            _ => return None,
        })
    }
}
#[lib]
mod io {

    #[native_function]
    fn input() -> String {
        let mut out = String::new();
        match std::io::stdin().read_line(&mut out) {
            Ok(_) => (),
            Err(err) => println!("Error reading input steam {err}"),
        }
        out.trim().to_string()
    }
}

#[lib]
mod time {
    use std::time::{Duration, SystemTime};
    ///returns -1.0 if system time is before unix_epoch
    /// returns current time in seconds otherwise
    #[native_function]
    fn time() -> f64 {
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
    fn sleep(time: f64) -> i64 {
        if time < 0.0 {
            1
        } else {
            std::thread::sleep(Duration::from_secs_f64(time));
            0
        }
    }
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
                manager.get_global_scope_mut().add_native_function(&name,func)?;
            }

            Ok(())
        }
        //matches! didnt work
        pub fn is_a_std_lib(name:&str)->bool{
            match name{
                $($name)|+ => true,
                _=>false
            }
        }
    };
}

lib!("lang"=>lang,"io"=>io,"time"=>time);
