pub mod service;
pub use service::ClientService;

use brokerage_core::entities::client::{
    Client, ClientStatus, Gender, IdType, KycStatus, MaritalStatus, RiskProfile,
};
use chrono::NaiveDate;
use uuid::Uuid;

// ── form DTO (all strings — filled by the TUI form) ──────────────────────────

#[derive(Default, Clone, Debug)]
pub struct ClientFormData {
    // Personal
    pub first_name: String,
    pub middle_name: String,
    pub last_name: String,
    pub date_of_birth: String,   // "YYYY-MM-DD"
    pub gender: String,
    pub marital_status: String,
    pub nationality: String,
    pub country_of_residence: String,
    pub occupation: String,
    pub employer_name: String,
    pub annual_income: String,
    // Identity
    pub id_type: String,
    pub id_number: String,
    pub nida_number: String,
    pub passport_number: String,
    pub id_expiry_date: String,  // "YYYY-MM-DD" or empty
    pub tin_number: String,
    // CDS & Trading
    pub cds_number: String,
    pub risk_profile: String,
    pub investment_purpose: String,
    pub source_of_funds: String,
    pub is_pep: String,          // "Yes" | "No"
    // Contact
    pub email: String,
    pub phone_primary: String,
    pub phone_secondary: String,
    pub physical_address: String,
    pub region: String,
    pub postal_code: String,
    pub po_box: String,
    // Banking
    pub bank_name: String,
    pub bank_branch: String,
    pub bank_account_number: String,
    pub bank_account_type: String,
    // Next of Kin
    pub nok_name: String,
    pub nok_relationship: String,
    pub nok_phone: String,
    pub nok_email: String,
    // Status
    pub kyc_status: String,
    pub notes: String,
}

impl ClientFormData {
    pub fn validate(&self) -> Result<(), String> {
        if self.first_name.trim().is_empty() {
            return Err("First name is required".to_string());
        }
        if self.last_name.trim().is_empty() {
            return Err("Last name is required".to_string());
        }
        if self.phone_primary.trim().is_empty() {
            return Err("Primary phone number is required".to_string());
        }
        if self.date_of_birth.trim().is_empty() {
            return Err("Date of birth is required".to_string());
        }
        NaiveDate::parse_from_str(&self.date_of_birth, "%Y-%m-%d")
            .map_err(|_| "Date of birth must be in YYYY-MM-DD format".to_string())?;
        if !self.id_expiry_date.trim().is_empty() {
            NaiveDate::parse_from_str(&self.id_expiry_date, "%Y-%m-%d")
                .map_err(|_| "ID expiry date must be in YYYY-MM-DD format".to_string())?;
        }
        Ok(())
    }

    pub fn into_client(self, id: Uuid, account_number: String) -> Result<Client, String> {
        let dob = NaiveDate::parse_from_str(&self.date_of_birth, "%Y-%m-%d")
            .map_err(|_| "Invalid date of birth")?;

        let id_expiry = if self.id_expiry_date.trim().is_empty() {
            None
        } else {
            Some(
                NaiveDate::parse_from_str(&self.id_expiry_date, "%Y-%m-%d")
                    .map_err(|_| "Invalid ID expiry date")?,
            )
        };

        let opt = |s: String| -> Option<String> {
            if s.trim().is_empty() { None } else { Some(s) }
        };

        let now = chrono::Utc::now();

        Ok(Client {
            id,
            account_number,
            first_name: self.first_name,
            middle_name: opt(self.middle_name),
            last_name: self.last_name,
            date_of_birth: dob,
            gender: Gender::try_from(self.gender.as_str()).unwrap_or(Gender::Male),
            marital_status: MaritalStatus::try_from(self.marital_status.as_str())
                .unwrap_or(MaritalStatus::Single),
            nationality: self.nationality,
            country_of_residence: self.country_of_residence,
            occupation: opt(self.occupation),
            employer_name: opt(self.employer_name),
            annual_income: opt(self.annual_income),
            id_type: IdType::try_from(self.id_type.as_str()).unwrap_or(IdType::NationalId),
            id_number: self.id_number,
            nida_number: opt(self.nida_number),
            passport_number: opt(self.passport_number),
            id_expiry_date: id_expiry,
            tin_number: opt(self.tin_number),
            cds_number: opt(self.cds_number),
            risk_profile: RiskProfile::try_from(self.risk_profile.as_str())
                .unwrap_or(RiskProfile::Moderate),
            investment_purpose: opt(self.investment_purpose),
            source_of_funds: opt(self.source_of_funds),
            is_pep: matches!(self.is_pep.as_str(), "Yes" | "yes" | "true"),
            email: opt(self.email),
            phone_primary: self.phone_primary,
            phone_secondary: opt(self.phone_secondary),
            physical_address: opt(self.physical_address),
            region: opt(self.region),
            postal_code: opt(self.postal_code),
            po_box: opt(self.po_box),
            bank_name: opt(self.bank_name),
            bank_branch: opt(self.bank_branch),
            bank_account_number: opt(self.bank_account_number),
            bank_account_type: opt(self.bank_account_type),
            nok_name: opt(self.nok_name),
            nok_relationship: opt(self.nok_relationship),
            nok_phone: opt(self.nok_phone),
            nok_email: opt(self.nok_email),
            kyc_status: KycStatus::try_from(self.kyc_status.as_str()).unwrap_or(KycStatus::Pending),
            status: ClientStatus::Pending,
            notes: opt(self.notes),
            created_at: now,
            updated_at: now,
        })
    }

    pub fn from_client(c: &Client) -> Self {
        ClientFormData {
            first_name: c.first_name.clone(),
            middle_name: c.middle_name.clone().unwrap_or_default(),
            last_name: c.last_name.clone(),
            date_of_birth: c.date_of_birth.format("%Y-%m-%d").to_string(),
            gender: c.gender.to_string(),
            marital_status: c.marital_status.to_string(),
            nationality: c.nationality.clone(),
            country_of_residence: c.country_of_residence.clone(),
            occupation: c.occupation.clone().unwrap_or_default(),
            employer_name: c.employer_name.clone().unwrap_or_default(),
            annual_income: c.annual_income.clone().unwrap_or_default(),
            id_type: c.id_type.to_string(),
            id_number: c.id_number.clone(),
            nida_number: c.nida_number.clone().unwrap_or_default(),
            passport_number: c.passport_number.clone().unwrap_or_default(),
            id_expiry_date: c
                .id_expiry_date
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_default(),
            tin_number: c.tin_number.clone().unwrap_or_default(),
            cds_number: c.cds_number.clone().unwrap_or_default(),
            risk_profile: c.risk_profile.to_string(),
            investment_purpose: c.investment_purpose.clone().unwrap_or_default(),
            source_of_funds: c.source_of_funds.clone().unwrap_or_default(),
            is_pep: if c.is_pep { "Yes".to_string() } else { "No".to_string() },
            email: c.email.clone().unwrap_or_default(),
            phone_primary: c.phone_primary.clone(),
            phone_secondary: c.phone_secondary.clone().unwrap_or_default(),
            physical_address: c.physical_address.clone().unwrap_or_default(),
            region: c.region.clone().unwrap_or_default(),
            postal_code: c.postal_code.clone().unwrap_or_default(),
            po_box: c.po_box.clone().unwrap_or_default(),
            bank_name: c.bank_name.clone().unwrap_or_default(),
            bank_branch: c.bank_branch.clone().unwrap_or_default(),
            bank_account_number: c.bank_account_number.clone().unwrap_or_default(),
            bank_account_type: c.bank_account_type.clone().unwrap_or_default(),
            nok_name: c.nok_name.clone().unwrap_or_default(),
            nok_relationship: c.nok_relationship.clone().unwrap_or_default(),
            nok_phone: c.nok_phone.clone().unwrap_or_default(),
            nok_email: c.nok_email.clone().unwrap_or_default(),
            kyc_status: c.kyc_status.to_string(),
            notes: c.notes.clone().unwrap_or_default(),
        }
    }
}
