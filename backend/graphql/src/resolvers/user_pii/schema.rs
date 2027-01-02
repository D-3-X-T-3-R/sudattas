//! P2 Data retention: export current user's PII (no password).

use juniper::GraphQLObject;

#[derive(GraphQLObject)]
#[graphql(description = "Current user PII export (data retention / GDPR)")]
pub struct UserPiiExport {
    /// As text: GraphQL's `Int` has only 32 bits.
    pub user_id: String,
    pub email: String,
    pub full_name: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub create_date: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    /// "male" | "female" | "other"
    pub gender: Option<String>,
    /// ISO yyyy-mm-dd
    pub date_of_birth: Option<String>,
}
