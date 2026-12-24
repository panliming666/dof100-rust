-- Explicit disposable MySQL 8.4 schema v2 fixture only. Do not apply to v1. Never apply to a production/C# server.
-- The caller must create a fresh isolated server with skip_networking=ON,
-- local_infile=OFF and max_allowed_packet>=64MiB, then substitute only
-- __MARKER_HEX__ (exactly 32 hex digits) and __PASSWORD_HEX__ (random hex).
-- No IF NOT EXISTS or DROP: an existing schema/account causes failure.
CREATE DATABASE dof100_rust_test;
CREATE USER 'dof100_rust_test'@'localhost' IDENTIFIED BY '__PASSWORD_HEX__';
USE dof100_rust_test;
CREATE TABLE dof100_rust_schema (
    singleton TINYINT UNSIGNED NOT NULL PRIMARY KEY,
    schema_version INT UNSIGNED NOT NULL,
    rules_generation BIGINT UNSIGNED NOT NULL,
    marker BINARY(16) NOT NULL,
    CHECK (singleton = 1),
    CHECK (schema_version = 2),
    CHECK (rules_generation > 0)
) ENGINE=InnoDB;
INSERT INTO dof100_rust_schema VALUES (1,2,1,UNHEX('__MARKER_HEX__'));
CREATE TABLE dof100_rust_characters (
    character_id BIGINT UNSIGNED NOT NULL PRIMARY KEY,
    owner_id BIGINT UNSIGNED NOT NULL,
    revision BIGINT UNSIGNED NOT NULL,
    snapshot LONGBLOB NOT NULL,
    CHECK (character_id > 0),
    CHECK (owner_id > 0),
    CHECK (OCTET_LENGTH(snapshot) BETWEEN 1 AND 16777216)
) ENGINE=InnoDB;
CREATE TABLE dof100_rust_account_cargo (
    account_id BIGINT UNSIGNED NOT NULL PRIMARY KEY,
    revision BIGINT UNSIGNED NOT NULL,
    capacity TINYINT UNSIGNED NOT NULL,
    CHECK (account_id > 0),
    CHECK (capacity IN (0,1))
) ENGINE=InnoDB;
-- Only this explicitly initialized disposable fixture has these known headers.
-- Do not infer any other account or create a header on a role read.
INSERT INTO dof100_rust_account_cargo VALUES
    (100,0,0),(101,0,0),(102,18446744073709551615,0),(103,0,0),
    (104,0,0),(105,0,0),(106,0,0),(107,0,0),(108,0,0),(109,1,1);
-- Typed-service tests use a separate fresh instance with distinct rules/catalog.
INSERT INTO dof100_rust_account_cargo VALUES
    (110,0,0),(111,0,0),(112,0,0),(113,0,0),(114,0,0);
DELIMITER //
CREATE TRIGGER dof100_rust_test_reject_update BEFORE UPDATE ON dof100_rust_characters
FOR EACH ROW
BEGIN
    IF NEW.character_id IN (900,1900,2900,3900,4900) THEN
        SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'synthetic rollback fixture';
    END IF;
END//
DELIMITER ;
GRANT SELECT ON dof100_rust_test.dof100_rust_schema TO 'dof100_rust_test'@'localhost';
GRANT SELECT,INSERT,UPDATE ON dof100_rust_test.dof100_rust_characters TO 'dof100_rust_test'@'localhost';
GRANT SELECT,UPDATE ON dof100_rust_test.dof100_rust_account_cargo TO 'dof100_rust_test'@'localhost';
