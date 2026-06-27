use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ── enums ─────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Gender {
    Male,
    Female,
    Other,
}

impl std::fmt::Display for Gender {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Gender::Male => write!(f, "Male"),
            Gender::Female => write!(f, "Female"),
            Gender::Other => write!(f, "Other"),
        }
    }
}

impl TryFrom<&str> for Gender {
    type Error = String;
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        match s {
            "Male" => Ok(Gender::Male),
            "Female" => Ok(Gender::Female),
            "Other" => Ok(Gender::Other),
            _ => Err(format!("Unknown gender: {s}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum MaritalStatus {
    Single,
    Married,
    Divorced,
    Widowed,
}

impl std::fmt::Display for MaritalStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MaritalStatus::Single => write!(f, "Single"),
            MaritalStatus::Married => write!(f, "Married"),
            MaritalStatus::Divorced => write!(f, "Divorced"),
            MaritalStatus::Widowed => write!(f, "Widowed"),
        }
    }
}

impl TryFrom<&str> for MaritalStatus {
    type Error = String;
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        match s {
            "Single" => Ok(MaritalStatus::Single),
            "Married" => Ok(MaritalStatus::Married),
            "Divorced" => Ok(MaritalStatus::Divorced),
            "Widowed" => Ok(MaritalStatus::Widowed),
            _ => Err(format!("Unknown marital status: {s}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum IdType {
    NationalId,
    Passport,
    VoterId,
    DriversLicense,
}

impl std::fmt::Display for IdType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IdType::NationalId => write!(f, "National ID (NIDA)"),
            IdType::Passport => write!(f, "Passport"),
            IdType::VoterId => write!(f, "Voter ID"),
            IdType::DriversLicense => write!(f, "Driver's License"),
        }
    }
}

impl TryFrom<&str> for IdType {
    type Error = String;
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        match s {
            "National ID (NIDA)" | "NationalId" | "National ID" => Ok(IdType::NationalId),
            "Passport" => Ok(IdType::Passport),
            "Voter ID" => Ok(IdType::VoterId),
            "Driver's License" | "DriversLicense" => Ok(IdType::DriversLicense),
            _ => Err(format!("Unknown ID type: {s}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum RiskProfile {
    Conservative,
    Moderate,
    Aggressive,
}

impl std::fmt::Display for RiskProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RiskProfile::Conservative => write!(f, "Conservative"),
            RiskProfile::Moderate => write!(f, "Moderate"),
            RiskProfile::Aggressive => write!(f, "Aggressive"),
        }
    }
}

impl TryFrom<&str> for RiskProfile {
    type Error = String;
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        match s {
            "Conservative" => Ok(RiskProfile::Conservative),
            "Moderate" => Ok(RiskProfile::Moderate),
            "Aggressive" => Ok(RiskProfile::Aggressive),
            _ => Err(format!("Unknown risk profile: {s}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum KycStatus {
    Pending,
    Approved,
    Rejected,
}

impl std::fmt::Display for KycStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KycStatus::Pending => write!(f, "Pending"),
            KycStatus::Approved => write!(f, "Approved"),
            KycStatus::Rejected => write!(f, "Rejected"),
        }
    }
}

impl TryFrom<&str> for KycStatus {
    type Error = String;
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        match s {
            "Pending" => Ok(KycStatus::Pending),
            "Approved" => Ok(KycStatus::Approved),
            "Rejected" => Ok(KycStatus::Rejected),
            _ => Err(format!("Unknown KYC status: {s}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ClientStatus {
    Pending,
    Active,
    Suspended,
    Closed,
}

impl std::fmt::Display for ClientStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClientStatus::Pending => write!(f, "Pending"),
            ClientStatus::Active => write!(f, "Active"),
            ClientStatus::Suspended => write!(f, "Suspended"),
            ClientStatus::Closed => write!(f, "Closed"),
        }
    }
}

impl TryFrom<&str> for ClientStatus {
    type Error = String;
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        match s {
            "Pending" => Ok(ClientStatus::Pending),
            "Active" => Ok(ClientStatus::Active),
            "Suspended" => Ok(ClientStatus::Suspended),
            "Closed" => Ok(ClientStatus::Closed),
            _ => Err(format!("Unknown client status: {s}")),
        }
    }
}

// ── entity ────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Client {
    pub id: Uuid,
    pub account_number: String,

    // Personal
    pub first_name: String,
    pub middle_name: Option<String>,
    pub last_name: String,
    pub date_of_birth: NaiveDate,
    pub gender: Gender,
    pub marital_status: MaritalStatus,
    pub nationality: String,
    pub country_of_residence: String,
    pub occupation: Option<String>,
    pub employer_name: Option<String>,
    pub annual_income: Option<String>,

    // Identity
    pub id_type: IdType,
    pub id_number: String,
    pub nida_number: Option<String>,
    pub passport_number: Option<String>,
    pub id_expiry_date: Option<NaiveDate>,
    pub tin_number: Option<String>,

    // CDS & Trading
    pub cds_number: Option<String>,
    pub risk_profile: RiskProfile,
    pub investment_purpose: Option<String>,
    pub source_of_funds: Option<String>,
    pub is_pep: bool,

    // Contact
    pub email: Option<String>,
    pub phone_primary: String,
    pub phone_secondary: Option<String>,
    pub physical_address: Option<String>,
    pub region: Option<String>,
    pub postal_code: Option<String>,
    pub po_box: Option<String>,

    // Banking
    pub bank_name: Option<String>,
    pub bank_branch: Option<String>,
    pub bank_account_number: Option<String>,
    pub bank_account_type: Option<String>,

    // Next of Kin
    pub nok_name: Option<String>,
    pub nok_relationship: Option<String>,
    pub nok_phone: Option<String>,
    pub nok_email: Option<String>,

    // Status
    pub kyc_status: KycStatus,
    pub status: ClientStatus,
    pub notes: Option<String>,

    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Client {
    pub fn full_name(&self) -> String {
        match &self.middle_name {
            Some(m) if !m.is_empty() => {
                format!("{} {} {}", self.first_name, m, self.last_name)
            }
            _ => format!("{} {}", self.first_name, self.last_name),
        }
    }
}
