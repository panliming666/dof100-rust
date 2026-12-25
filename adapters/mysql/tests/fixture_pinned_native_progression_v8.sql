-- Explicit independent native birth fixture schema v8, NOT a v1-v7 upgrade
-- or original C# storage. Use only a fresh isolated MySQL 8.4 Unix socket.
CREATE DATABASE dof100_rust_pinned_progress_test;
CREATE USER 'dof100_rust_pinned_progress_test'@'localhost' IDENTIFIED BY '__PASSWORD_HEX__';
USE dof100_rust_pinned_progress_test;
CREATE TABLE pinned_progress_schema (
    singleton TINYINT UNSIGNED PRIMARY KEY,
    schema_version INT UNSIGNED NOT NULL,
    rules_generation BIGINT UNSIGNED NOT NULL,
    marker BINARY(16) NOT NULL,
    CHECK (singleton=1),
    CHECK (schema_version=8),
    CHECK (rules_generation>0)
) ENGINE=InnoDB;
INSERT INTO pinned_progress_schema VALUES (1,8,1,UNHEX('__MARKER_HEX__'));
CREATE TABLE pinned_progress_realms (
    realm_id BIGINT UNSIGNED PRIMARY KEY,
    world_revision BIGINT UNSIGNED NOT NULL,
    next_id INT UNSIGNED NOT NULL,
    configured_max INT NOT NULL,
    name_mode TINYINT UNSIGNED NOT NULL,
    profile_id VARBINARY(128) NOT NULL,
    profile_hash BINARY(32) NOT NULL,
    CHECK (realm_id>0),
    CHECK (name_mode=4),
    CHECK (OCTET_LENGTH(profile_id) BETWEEN 1 AND 128),
    CHECK (next_id BETWEEN 1 AND 65536)
) ENGINE=InnoDB;
CREATE TABLE pinned_progress_accounts (
    realm_id BIGINT UNSIGNED NOT NULL,
    owner_id BIGINT UNSIGNED NOT NULL,
    roster_revision BIGINT UNSIGNED NOT NULL,
    cera_amount INT NULL,
    wallet_revision BIGINT UNSIGNED NULL,
    PRIMARY KEY(realm_id,owner_id),
    FOREIGN KEY(realm_id) REFERENCES pinned_progress_realms(realm_id),
    CHECK (owner_id>0),
    CHECK ((cera_amount IS NULL AND wallet_revision IS NULL) OR
           (cera_amount IS NOT NULL AND cera_amount>=0 AND wallet_revision IS NOT NULL))
) ENGINE=InnoDB;
CREATE TABLE pinned_progress_roles (
    realm_id BIGINT UNSIGNED NOT NULL,
    role_id SMALLINT UNSIGNED NOT NULL,
    owner_id BIGINT UNSIGNED NOT NULL,
    slot TINYINT UNSIGNED NOT NULL,
    raw_name VARBINARY(12) NOT NULL,
    name_key VARBINARY(48) NOT NULL,
    job TINYINT UNSIGNED NOT NULL,
    branch TINYINT UNSIGNED NOT NULL,
    role_revision BIGINT UNSIGNED NOT NULL,
    birth_payload BLOB NOT NULL,
    live_payload MEDIUMBLOB NOT NULL,
    PRIMARY KEY(realm_id,role_id),
    UNIQUE KEY realm_name(realm_id,name_key),
    UNIQUE KEY owner_slot(realm_id,owner_id,slot),
    FOREIGN KEY(realm_id,owner_id) REFERENCES pinned_progress_accounts(realm_id,owner_id),
    CHECK (role_id>0),
    CHECK (slot<50),
    CHECK (OCTET_LENGTH(raw_name) BETWEEN 1 AND 12),
    CHECK (OCTET_LENGTH(name_key) BETWEEN 4 AND 48 AND MOD(OCTET_LENGTH(name_key),4)=0),
    CHECK (job<16 AND branch<6),
    CHECK (OCTET_LENGTH(birth_payload) BETWEEN 1 AND 65535),
    CHECK (OCTET_LENGTH(live_payload) BETWEEN 1 AND 131072)
) ENGINE=InnoDB;
INSERT INTO pinned_progress_realms VALUES
    (8001,100,100,32,4,'nnc1-dotnet10.0.16-linux-x64-icu78.2:9a96cd9bbc1ebe3b1b31db13c009b6f27a76f9cbd02fc533e0e7107bc2e7de38',UNHEX('9a96cd9bbc1ebe3b1b31db13c009b6f27a76f9cbd02fc533e0e7107bc2e7de38')),
    -- Independent malformed admin-only test row: unsupported profile, no accounts.
    (8002,0,1,32,4,'unverified',UNHEX(REPEAT('00',32)));
INSERT INTO pinned_progress_accounts VALUES
    (8001,1,10,0,7),
    (8001,2,20,2147483647,8),
    (8001,5,50,123,10);
-- Reject the second live transition for owner 5, after the role UPDATE.
-- A birth and ordinary tutorial flag remain legitimate. Fixed Lv2 must roll back.
DELIMITER //
CREATE TRIGGER pinned_progress_test_reject_world BEFORE UPDATE ON pinned_progress_realms
FOR EACH ROW
BEGIN
    IF NEW.next_id=OLD.next_id AND EXISTS (
        SELECT 1 FROM pinned_progress_roles
        WHERE realm_id=NEW.realm_id AND owner_id=5 AND role_revision>=2
    ) THEN
        SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic live role update rollback fixture';
    END IF;
END//
DELIMITER ;
GRANT SELECT ON dof100_rust_pinned_progress_test.pinned_progress_schema TO 'dof100_rust_pinned_progress_test'@'localhost';
GRANT SELECT,UPDATE (next_id,world_revision) ON dof100_rust_pinned_progress_test.pinned_progress_realms TO 'dof100_rust_pinned_progress_test'@'localhost';
GRANT SELECT,UPDATE (roster_revision) ON dof100_rust_pinned_progress_test.pinned_progress_accounts TO 'dof100_rust_pinned_progress_test'@'localhost';
GRANT SELECT,INSERT,UPDATE (role_revision,live_payload) ON dof100_rust_pinned_progress_test.pinned_progress_roles TO 'dof100_rust_pinned_progress_test'@'localhost';
