-- Explicit disposable MySQL 8.4 fixture only. Never apply to a production/C# server.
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
    CHECK (schema_version = 1),
    CHECK (rules_generation > 0)
) ENGINE=InnoDB;
INSERT INTO dof100_rust_schema VALUES (1,1,1,UNHEX('__MARKER_HEX__'));
CREATE TABLE dof100_rust_characters (
    character_id BIGINT UNSIGNED NOT NULL PRIMARY KEY,
    owner_id BIGINT UNSIGNED NOT NULL,
    revision BIGINT UNSIGNED NOT NULL,
    snapshot LONGBLOB NOT NULL,
    CHECK (character_id > 0),
    CHECK (owner_id > 0),
    CHECK (OCTET_LENGTH(snapshot) BETWEEN 1 AND 16777216)
) ENGINE=InnoDB;
DELIMITER //
CREATE TRIGGER dof100_rust_test_reject_update BEFORE UPDATE ON dof100_rust_characters
FOR EACH ROW
BEGIN
    IF NEW.character_id IN (900,1900,6900,7900,10900) THEN
        SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'synthetic rollback fixture';
    END IF;
END//
DELIMITER ;
GRANT SELECT ON dof100_rust_test.dof100_rust_schema TO 'dof100_rust_test'@'localhost';
GRANT SELECT,INSERT,UPDATE ON dof100_rust_test.dof100_rust_characters TO 'dof100_rust_test'@'localhost';
