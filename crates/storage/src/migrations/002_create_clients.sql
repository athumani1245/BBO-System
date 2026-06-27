CREATE TABLE IF NOT EXISTS clients (
    id                      UUID            PRIMARY KEY,
    account_number          VARCHAR(30)     NOT NULL UNIQUE,

    -- Personal
    first_name              VARCHAR(100)    NOT NULL,
    middle_name             VARCHAR(100),
    last_name               VARCHAR(100)    NOT NULL,
    date_of_birth           DATE            NOT NULL,
    gender                  VARCHAR(20)     NOT NULL,
    marital_status          VARCHAR(20)     NOT NULL,
    nationality             VARCHAR(100)    NOT NULL,
    country_of_residence    VARCHAR(100)    NOT NULL,
    occupation              VARCHAR(100),
    employer_name           VARCHAR(200),
    annual_income           VARCHAR(50),

    -- Identity
    id_type                 VARCHAR(40)     NOT NULL,
    id_number               VARCHAR(50)     NOT NULL,
    nida_number             VARCHAR(25),
    passport_number         VARCHAR(25),
    id_expiry_date          DATE,
    tin_number              VARCHAR(20),

    -- CDS & Trading
    cds_number              VARCHAR(20),
    risk_profile            VARCHAR(20)     NOT NULL DEFAULT 'Moderate',
    investment_purpose      VARCHAR(300),
    source_of_funds         VARCHAR(100),
    is_pep                  BOOLEAN         NOT NULL DEFAULT FALSE,

    -- Contact
    email                   VARCHAR(200),
    phone_primary           VARCHAR(20)     NOT NULL,
    phone_secondary         VARCHAR(20),
    physical_address        TEXT,
    region                  VARCHAR(100),
    postal_code             VARCHAR(20),
    po_box                  VARCHAR(20),

    -- Banking & Settlement
    bank_name               VARCHAR(100),
    bank_branch             VARCHAR(100),
    bank_account_number     VARCHAR(30),
    bank_account_type       VARCHAR(20),

    -- Next of Kin
    nok_name                VARCHAR(200),
    nok_relationship        VARCHAR(50),
    nok_phone               VARCHAR(20),
    nok_email               VARCHAR(200),

    -- Status
    kyc_status              VARCHAR(20)     NOT NULL DEFAULT 'Pending',
    status                  VARCHAR(20)     NOT NULL DEFAULT 'Pending',
    notes                   TEXT,

    created_at              TIMESTAMPTZ     NOT NULL DEFAULT NOW(),
    updated_at              TIMESTAMPTZ     NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_clients_account ON clients(account_number);
CREATE INDEX IF NOT EXISTS idx_clients_cds     ON clients(cds_number);
CREATE INDEX IF NOT EXISTS idx_clients_nida    ON clients(nida_number);
