use async_trait::async_trait;
use brokerage_core::entities::client::{
    Client, ClientStatus, Gender, IdType, KycStatus, MaritalStatus, RiskProfile,
};
use brokerage_core::errors::CoreError;
use chrono::{DateTime, NaiveDate, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::traits::ClientRepository;

pub struct PostgresClientRepository {
    pool: PgPool,
}

impl PostgresClientRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

// ── raw DB row ────────────────────────────────────────────────────────────────

#[derive(sqlx::FromRow)]
struct ClientRow {
    id: Uuid,
    account_number: String,
    first_name: String,
    middle_name: Option<String>,
    last_name: String,
    date_of_birth: NaiveDate,
    gender: String,
    marital_status: String,
    nationality: String,
    country_of_residence: String,
    occupation: Option<String>,
    employer_name: Option<String>,
    annual_income: Option<String>,
    id_type: String,
    id_number: String,
    nida_number: Option<String>,
    passport_number: Option<String>,
    id_expiry_date: Option<NaiveDate>,
    tin_number: Option<String>,
    cds_number: Option<String>,
    risk_profile: String,
    investment_purpose: Option<String>,
    source_of_funds: Option<String>,
    is_pep: bool,
    email: Option<String>,
    phone_primary: String,
    phone_secondary: Option<String>,
    physical_address: Option<String>,
    region: Option<String>,
    postal_code: Option<String>,
    po_box: Option<String>,
    bank_name: Option<String>,
    bank_branch: Option<String>,
    bank_account_number: Option<String>,
    bank_account_type: Option<String>,
    nok_name: Option<String>,
    nok_relationship: Option<String>,
    nok_phone: Option<String>,
    nok_email: Option<String>,
    kyc_status: String,
    status: String,
    notes: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl TryFrom<ClientRow> for Client {
    type Error = CoreError;

    fn try_from(r: ClientRow) -> Result<Self, Self::Error> {
        let map = |e: String| CoreError::Database(e);

        Ok(Client {
            id: r.id,
            account_number: r.account_number,
            first_name: r.first_name,
            middle_name: r.middle_name,
            last_name: r.last_name,
            date_of_birth: r.date_of_birth,
            gender: Gender::try_from(r.gender.as_str()).map_err(map)?,
            marital_status: MaritalStatus::try_from(r.marital_status.as_str()).map_err(map)?,
            nationality: r.nationality,
            country_of_residence: r.country_of_residence,
            occupation: r.occupation,
            employer_name: r.employer_name,
            annual_income: r.annual_income,
            id_type: IdType::try_from(r.id_type.as_str()).map_err(map)?,
            id_number: r.id_number,
            nida_number: r.nida_number,
            passport_number: r.passport_number,
            id_expiry_date: r.id_expiry_date,
            tin_number: r.tin_number,
            cds_number: r.cds_number,
            risk_profile: RiskProfile::try_from(r.risk_profile.as_str()).map_err(map)?,
            investment_purpose: r.investment_purpose,
            source_of_funds: r.source_of_funds,
            is_pep: r.is_pep,
            email: r.email,
            phone_primary: r.phone_primary,
            phone_secondary: r.phone_secondary,
            physical_address: r.physical_address,
            region: r.region,
            postal_code: r.postal_code,
            po_box: r.po_box,
            bank_name: r.bank_name,
            bank_branch: r.bank_branch,
            bank_account_number: r.bank_account_number,
            bank_account_type: r.bank_account_type,
            nok_name: r.nok_name,
            nok_relationship: r.nok_relationship,
            nok_phone: r.nok_phone,
            nok_email: r.nok_email,
            kyc_status: KycStatus::try_from(r.kyc_status.as_str()).map_err(map)?,
            status: ClientStatus::try_from(r.status.as_str()).map_err(map)?,
            notes: r.notes,
            created_at: r.created_at,
            updated_at: r.updated_at,
        })
    }
}

// ── trait implementation ──────────────────────────────────────────────────────

#[async_trait]
impl ClientRepository for PostgresClientRepository {
    async fn find_all(&self) -> Result<Vec<Client>, CoreError> {
        let rows = sqlx::query_as::<_, ClientRow>(
            "SELECT * FROM clients ORDER BY created_at DESC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| CoreError::Database(e.to_string()))?;

        rows.into_iter().map(Client::try_from).collect()
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<Client>, CoreError> {
        let row = sqlx::query_as::<_, ClientRow>("SELECT * FROM clients WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| CoreError::Database(e.to_string()))?;

        row.map(Client::try_from).transpose()
    }

    async fn find_by_account(&self, account: &str) -> Result<Option<Client>, CoreError> {
        let row =
            sqlx::query_as::<_, ClientRow>("SELECT * FROM clients WHERE account_number = $1")
                .bind(account)
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| CoreError::Database(e.to_string()))?;

        row.map(Client::try_from).transpose()
    }

    async fn create(&self, c: Client) -> Result<Client, CoreError> {
        let row = sqlx::query_as::<_, ClientRow>(
            r#"
            INSERT INTO clients (
                id, account_number,
                first_name, middle_name, last_name, date_of_birth, gender, marital_status,
                nationality, country_of_residence, occupation, employer_name, annual_income,
                id_type, id_number, nida_number, passport_number, id_expiry_date, tin_number,
                cds_number, risk_profile, investment_purpose, source_of_funds, is_pep,
                email, phone_primary, phone_secondary, physical_address, region, postal_code, po_box,
                bank_name, bank_branch, bank_account_number, bank_account_type,
                nok_name, nok_relationship, nok_phone, nok_email,
                kyc_status, status, notes, created_at, updated_at
            ) VALUES (
                $1, $2,
                $3, $4, $5, $6, $7, $8,
                $9, $10, $11, $12, $13,
                $14, $15, $16, $17, $18, $19,
                $20, $21, $22, $23, $24,
                $25, $26, $27, $28, $29, $30, $31,
                $32, $33, $34, $35,
                $36, $37, $38, $39,
                $40, $41, $42, $43, $44
            ) RETURNING *
            "#,
        )
        .bind(c.id)
        .bind(&c.account_number)
        .bind(&c.first_name)
        .bind(&c.middle_name)
        .bind(&c.last_name)
        .bind(c.date_of_birth)
        .bind(c.gender.to_string())
        .bind(c.marital_status.to_string())
        .bind(&c.nationality)
        .bind(&c.country_of_residence)
        .bind(&c.occupation)
        .bind(&c.employer_name)
        .bind(&c.annual_income)
        .bind(c.id_type.to_string())
        .bind(&c.id_number)
        .bind(&c.nida_number)
        .bind(&c.passport_number)
        .bind(c.id_expiry_date)
        .bind(&c.tin_number)
        .bind(&c.cds_number)
        .bind(c.risk_profile.to_string())
        .bind(&c.investment_purpose)
        .bind(&c.source_of_funds)
        .bind(c.is_pep)
        .bind(&c.email)
        .bind(&c.phone_primary)
        .bind(&c.phone_secondary)
        .bind(&c.physical_address)
        .bind(&c.region)
        .bind(&c.postal_code)
        .bind(&c.po_box)
        .bind(&c.bank_name)
        .bind(&c.bank_branch)
        .bind(&c.bank_account_number)
        .bind(&c.bank_account_type)
        .bind(&c.nok_name)
        .bind(&c.nok_relationship)
        .bind(&c.nok_phone)
        .bind(&c.nok_email)
        .bind(c.kyc_status.to_string())
        .bind(c.status.to_string())
        .bind(&c.notes)
        .bind(c.created_at)
        .bind(c.updated_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| CoreError::Database(e.to_string()))?;

        Client::try_from(row)
    }

    async fn update(&self, c: Client) -> Result<Client, CoreError> {
        let row = sqlx::query_as::<_, ClientRow>(
            r#"
            UPDATE clients SET
                account_number = $2,
                first_name = $3, middle_name = $4, last_name = $5, date_of_birth = $6,
                gender = $7, marital_status = $8, nationality = $9, country_of_residence = $10,
                occupation = $11, employer_name = $12, annual_income = $13,
                id_type = $14, id_number = $15, nida_number = $16, passport_number = $17,
                id_expiry_date = $18, tin_number = $19,
                cds_number = $20, risk_profile = $21, investment_purpose = $22,
                source_of_funds = $23, is_pep = $24,
                email = $25, phone_primary = $26, phone_secondary = $27,
                physical_address = $28, region = $29, postal_code = $30, po_box = $31,
                bank_name = $32, bank_branch = $33, bank_account_number = $34, bank_account_type = $35,
                nok_name = $36, nok_relationship = $37, nok_phone = $38, nok_email = $39,
                kyc_status = $40, status = $41, notes = $42,
                updated_at = $43
            WHERE id = $1
            RETURNING *
            "#,
        )
        .bind(c.id)
        .bind(&c.account_number)
        .bind(&c.first_name)
        .bind(&c.middle_name)
        .bind(&c.last_name)
        .bind(c.date_of_birth)
        .bind(c.gender.to_string())
        .bind(c.marital_status.to_string())
        .bind(&c.nationality)
        .bind(&c.country_of_residence)
        .bind(&c.occupation)
        .bind(&c.employer_name)
        .bind(&c.annual_income)
        .bind(c.id_type.to_string())
        .bind(&c.id_number)
        .bind(&c.nida_number)
        .bind(&c.passport_number)
        .bind(c.id_expiry_date)
        .bind(&c.tin_number)
        .bind(&c.cds_number)
        .bind(c.risk_profile.to_string())
        .bind(&c.investment_purpose)
        .bind(&c.source_of_funds)
        .bind(c.is_pep)
        .bind(&c.email)
        .bind(&c.phone_primary)
        .bind(&c.phone_secondary)
        .bind(&c.physical_address)
        .bind(&c.region)
        .bind(&c.postal_code)
        .bind(&c.po_box)
        .bind(&c.bank_name)
        .bind(&c.bank_branch)
        .bind(&c.bank_account_number)
        .bind(&c.bank_account_type)
        .bind(&c.nok_name)
        .bind(&c.nok_relationship)
        .bind(&c.nok_phone)
        .bind(&c.nok_email)
        .bind(c.kyc_status.to_string())
        .bind(c.status.to_string())
        .bind(&c.notes)
        .bind(chrono::Utc::now())
        .fetch_one(&self.pool)
        .await
        .map_err(|e| CoreError::Database(e.to_string()))?;

        Client::try_from(row)
    }

    async fn delete(&self, id: Uuid) -> Result<(), CoreError> {
        sqlx::query("DELETE FROM clients WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| CoreError::Database(e.to_string()))?;
        Ok(())
    }
}
