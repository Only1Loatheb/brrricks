use crate::builder::SerializationError;
use crate::frunk::hlist::{HCons, HList, HNil};
use crate::marker::{MaybeSend, MaybeSync};
use crate::param_list::contains::Contains;
use serde::Serialize;
use serde::de::DeserializeOwned;
use typenum::{B0, Unsigned};

#[doc(hidden)]
pub mod borrow_just;
#[doc(hidden)]
pub mod concat;
#[doc(hidden)]
pub mod contains;
#[doc(hidden)]
pub mod extract;
#[doc(hidden)]
pub mod intersect;
#[doc(hidden)]
pub mod union;

/// Serialized session parameters persisted between process interactions.
#[must_use]
#[derive(Debug, Clone, PartialEq, Eq, Default, Hash)]
pub struct SessionContext(Box<[u8]>);

impl SessionContext {
  /// Wraps raw serialized bytes into a [`SessionContext`].
  pub fn from_bytes(bytes: impl Into<Box<[u8]>>) -> Self {
    Self(bytes.into())
  }

  /// Borrows the underlying serialized bytes.
  #[must_use]
  pub fn as_bytes(&self) -> &[u8] {
    &self.0
  }

  /// Consumes this context and returns the underlying serialized bytes.
  #[must_use]
  pub fn into_bytes(self) -> Vec<u8> {
    self.0.into_vec()
  }
}

pub(crate) fn serialize_to_boxed_slice<T: Serialize + ?Sized>(value: &T) -> Result<Box<[u8]>, postcard::Error> {
  let size = postcard::serialize_with_flavor::<T, postcard::ser_flavors::Size, usize>(
    value,
    postcard::ser_flavors::Size::default(),
  )?;
  let buf = postcard::to_extend(value, Vec::with_capacity(size))?;
  Ok(buf.into_boxed_slice())
}

/// Use [`typenum::op`] to generate UID if the desired typenum const is missing.
pub trait ParamValue: Serialize + DeserializeOwned + MaybeSend + MaybeSync {
  type UID: Unsigned;
}

/// Macro to implement [`ParamValue`] for multiple types intended for use in a single process.
///
/// Ensures that no duplicate [`Unsigned`] are passed within one invocation at compile time.
///
/// # Usage:
/// ```
/// use type_process_builder::impl_param_value;
/// use serde::{Serialize, Deserialize};
/// use typenum::{U0, U1, U2};
///
/// #[derive(Serialize, Deserialize)]
/// struct ShortcodeString;
/// #[derive(Serialize, Deserialize)]
/// struct EntryParam;
/// #[derive(Serialize, Deserialize)]
/// struct Split1Param;
///
/// impl_param_value!(ShortcodeString, U0);
///
/// impl_param_value! {
///   EntryParam => U1,
///   Split1Param => U2,
/// }
/// ```
///
/// Passing duplicate typenum UIDs within the same invocation results in a compile-time error:
/// ```compile_fail,E0119
/// use type_process_builder::impl_param_value;
/// use serde::{Serialize, Deserialize};
/// use typenum::U0;
///
/// #[derive(Serialize, Deserialize)]
/// struct ParamA;
/// #[derive(Serialize, Deserialize)]
/// struct ParamB;
///
/// impl_param_value! {
///   ParamA => U0,
///   ParamB => U0, // conflicting implementations of trait `DuplicateParamUidInMacroInvocation` for type `UTerm`
/// }
/// ```
#[macro_export]
macro_rules! impl_param_value {
  ($type:ty, $uid:ty) => {
    impl $crate::param_list::ParamValue for $type {
      type UID = $uid;
    }
  };
  ($($type:ty => $uid:ty),* $(,)?) => {
    $(
      $crate::impl_param_value!($type, $uid);
    )*
    const _: () = {
      trait DuplicateParamUidInMacroInvocation {}
      $(
        impl DuplicateParamUidInMacroInvocation for $uid {}
      )*
    };
  };
}

pub(crate) mod sealed {
  use crate::builder::SerializationError;
  use crate::marker::{MaybeSend, MaybeSync};
  use serde::Serialize;
  use serde::de::DeserializeOwned;

  pub trait ParamList: Serialize + DeserializeOwned + MaybeSend + MaybeSync {
    fn deserialize_param_list(session_context: &[u8]) -> Result<Self, SerializationError> {
      postcard::from_bytes(session_context).map_err(SerializationError::from_postcard)
    }
  }

  pub trait Sealed {}
  impl Sealed for typenum::B0 {}
}

pub trait ParamList: sealed::ParamList + HList + Serialize + DeserializeOwned + MaybeSend + MaybeSync {
  fn serialize_param_list(&self) -> Result<SessionContext, SerializationError> {
    serialize_to_boxed_slice(self).map(SessionContext).map_err(SerializationError::from_postcard)
  }
}

impl sealed::ParamList for HNil {
  #[inline(always)]
  fn deserialize_param_list(_session_context: &[u8]) -> Result<Self, SerializationError> {
    Ok(HNil)
  }
}

impl ParamList for HNil {
  #[inline(always)]
  fn serialize_param_list(&self) -> Result<SessionContext, SerializationError> {
    Ok(SessionContext::default())
  }
}

#[doc(hidden)]
#[diagnostic::on_unimplemented(
  message = "cannot include parameter: duplicate parameter UID for `{Param}` found in ParamList",
  note = "Parameter `{Param}` appears multiple times in the parameter list, or multiple parameters share the same UID"
)]
pub trait PreventDuplicateParamUidInParamList<Param>: sealed::Sealed {}

impl<Param> PreventDuplicateParamUidInParamList<Param> for B0 {}

impl<Head: ParamValue, Tail: ParamList + Contains<Head>> sealed::ParamList for HCons<Head, Tail> where
  <Tail as Contains<Head>>::IsContained: PreventDuplicateParamUidInParamList<Head>
{
}

impl<Head: ParamValue, Tail: ParamList + Contains<Head>> ParamList for HCons<Head, Tail> where
  <Tail as Contains<Head>>::IsContained: PreventDuplicateParamUidInParamList<Head>
{
}
