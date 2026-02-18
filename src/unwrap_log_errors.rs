#[allow(dead_code)]
pub trait UnwrapOrLogErrors<T> {
    fn unwrap_or_log(self) -> T;
}

impl<E> UnwrapOrLogErrors<()> for Result<(), E>
where E: std::fmt::Display {
    #[inline]
    fn unwrap_or_log(self) -> () {
        match self {
            Ok(_) => (),
            Err(error) => {
                log::error!("{}", error);
                ()
            }
        }
    }
}

impl<T, E> UnwrapOrLogErrors<Option<T>> for Result<Option<T>, E>
where E: std::fmt::Display {
    #[inline]
    fn unwrap_or_log(self) -> Option<T> {
        match self {
            Ok(value) => value,
            Err(error) => {
                log::error!("{}", error);
                None
            }
        }
    }
}

#[allow(dead_code)]
pub trait OkOrLog<T> {
    fn ok_or_log(self) -> T;
}

impl<T, E> OkOrLog<Option<T>> for Result<T, E>
where E: std::fmt::Display {
    #[inline]
    fn ok_or_log(self) -> Option<T> {
        match self {
            Ok(value) => Some(value),
            Err(error) => {
                log::error!("{}", error);
                None
            }
        }
    }
}

#[macro_export]
macro_rules! some_or_return {
    ($e:expr) => {
        match $e {
            Some(value) => value,
            None => {
                return;
            }
        }
    };
}

#[macro_export]
macro_rules! ok_or_return {
    ($e:expr) => {
        match $e {
            Ok(value) => value,
            Err(error) => {
                log::error!("{}", error);
                return;
            }
        }
    };
}