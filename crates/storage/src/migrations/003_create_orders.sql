CREATE TABLE IF NOT EXISTS orders (
    id                      UUID            PRIMARY KEY,
    order_number            VARCHAR(30)     NOT NULL UNIQUE,
    client_id               UUID            REFERENCES clients(id) ON DELETE SET NULL,
    client_name             VARCHAR(255),

    order_type              VARCHAR(10)     NOT NULL,
    equity_symbol           VARCHAR(20)     NOT NULL,
    equity_name             VARCHAR(255)    NOT NULL DEFAULT '',
    quantity                BIGINT          NOT NULL,
    price_type              VARCHAR(20)     NOT NULL DEFAULT 'Market',
    order_price             FLOAT8          NOT NULL,
    market_price_at_order   FLOAT8          NOT NULL DEFAULT 0,
    total_value             FLOAT8          NOT NULL DEFAULT 0,
    commission              FLOAT8          NOT NULL DEFAULT 0,
    net_value               FLOAT8          NOT NULL DEFAULT 0,

    status                  VARCHAR(30)     NOT NULL DEFAULT 'Submitted',
    filled_quantity         BIGINT          NOT NULL DEFAULT 0,
    filled_price            FLOAT8,
    dse_reference           VARCHAR(100),
    notes                   TEXT,

    created_at              TIMESTAMPTZ     NOT NULL DEFAULT NOW(),
    updated_at              TIMESTAMPTZ     NOT NULL DEFAULT NOW(),
    filled_at               TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_orders_status        ON orders(status);
CREATE INDEX IF NOT EXISTS idx_orders_client_id     ON orders(client_id);
CREATE INDEX IF NOT EXISTS idx_orders_equity_symbol ON orders(equity_symbol);
CREATE INDEX IF NOT EXISTS idx_orders_created_at    ON orders(created_at DESC);
