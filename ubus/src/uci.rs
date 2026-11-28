use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::io::Result;

#[derive(Debug, Serialize)]
pub struct UbusUciAdd<T: Serialize> {
    pub config: String,
    #[serde(rename = "type")]
    pub type_: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub values: T,
}

#[derive(Debug, Serialize)]
pub struct UbusUciSet<'a, T: Serialize> {
    pub config: &'a str,
    pub section: &'a str,
    pub values: T,
}

#[derive(Debug, Serialize)]
pub struct UbusUciGet<'a> {
    pub config: &'a str,
    pub section: &'a str,
}

#[derive(Debug, Serialize)]
pub struct UbusUciGetOne<'a> {
    pub config: &'a str,
    pub section: &'a str,
    pub option: &'a str,
}

#[derive(Debug, Serialize)]
pub struct UbusUciCommit<'a> {
    pub config: &'a str,
}

#[derive(Debug, Deserialize)]
pub struct UbusUciAddResult {
    pub section: String,
}

#[derive(Debug, Deserialize)]
#[serde(bound(deserialize = ""))]
pub struct UbusUciGetResult<T: 'static + DeserializeOwned> {
    pub values: T,
}

#[derive(Debug, Deserialize)]
#[serde(bound(deserialize = ""))]
pub struct UbusUciGetOneResult<T: 'static + DeserializeOwned> {
    pub value: T,
}

super::ubus_intf!(Uci, "uci");

impl<'a> UbusUci<'a> {
    super::ubus_rpc!(get[T], UbusUciGetResult<T>, UbusUciGet<'_>);
    super::ubus_rpc!(get_one => "get" [T], UbusUciGetOneResult<T>, UbusUciGetOne<'_>);
    super::ubus_rpc!(add[T], UbusUciAddResult, UbusUciAdd<T>);
    super::ubus_rpc!(set[T], (), UbusUciSet<'_, T>);
    super::ubus_rpc!(delete_one, (), UbusUciGetOne<'_>);
    super::ubus_rpc!(commit, (), UbusUciCommit<'_>);
}

impl<'a> UbusUci<'a> {
    pub async fn commit_config(&self, config: impl AsRef<str>) -> Result<()> {
        match self
            .commit(UbusUciCommit {
                config: config.as_ref(),
            })
            .await
        {
            Ok(_) => Ok(()),
            Err(err) if err.kind() == ErrorKind::UnexpectedEof => Ok(()),
            Err(err) => Err(err),
        }
    }
}
