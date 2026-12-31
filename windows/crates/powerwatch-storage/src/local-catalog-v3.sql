CREATE TABLE local_address_catalog (
    key TEXT PRIMARY KEY,
    oblast_id TEXT NOT NULL,
    settlement_id TEXT NOT NULL,
    operator_id TEXT NOT NULL,
    provider_id TEXT NOT NULL,
    street_id TEXT NOT NULL,
    street_name TEXT NOT NULL,
    street_norm TEXT NOT NULL,
    house_id TEXT NOT NULL,
    house_name TEXT NOT NULL,
    house_norm TEXT NOT NULL,
    checked_at TEXT NOT NULL
);
CREATE INDEX local_catalog_streets ON local_address_catalog(oblast_id,settlement_id,street_norm);
CREATE INDEX local_catalog_houses ON local_address_catalog(settlement_id,street_id,house_norm);
PRAGMA user_version = 3;
