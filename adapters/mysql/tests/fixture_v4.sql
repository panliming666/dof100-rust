-- Explicit disposable MySQL 8.4 ordinary battle-pass fixture (independent marker4).
-- Not a migration or v3 superset; never apply to C# or any existing server.
-- Separate server: skip_networking=ON, local_infile=OFF, max_allowed_packet>=64MiB.
-- Substitute only fresh __MARKER_HEX__ and random __PASSWORD_HEX__.
-- The admin separately pipes output of example battle_pass_fixture_seed; runtime cannot insert.
CREATE DATABASE dof100_rust_test;
CREATE USER 'dof100_rust_test'@'localhost' IDENTIFIED BY '__PASSWORD_HEX__';
USE dof100_rust_test;
CREATE TABLE dof100_rust_schema (
    singleton TINYINT UNSIGNED NOT NULL PRIMARY KEY,
    schema_version INT UNSIGNED NOT NULL,
    rules_generation BIGINT UNSIGNED NOT NULL,
    marker BINARY(16) NOT NULL,
    CHECK (singleton = 1),
    CHECK (schema_version = 4),
    CHECK (rules_generation > 0)
) ENGINE=InnoDB;
INSERT INTO dof100_rust_schema VALUES (1,4,1,UNHEX('__MARKER_HEX__'));
CREATE TABLE dof100_rust_characters (
    character_id BIGINT UNSIGNED NOT NULL PRIMARY KEY,
    owner_id BIGINT UNSIGNED NOT NULL,
    revision BIGINT UNSIGNED NOT NULL,
    snapshot LONGBLOB NOT NULL,
    CHECK (character_id > 0),
    CHECK (owner_id > 0),
    CHECK (OCTET_LENGTH(snapshot) BETWEEN 1 AND 16777216)
) ENGINE=InnoDB;
CREATE TABLE dof100_rust_battle_pass (
    account_id BIGINT UNSIGNED NOT NULL PRIMARY KEY,
    revision BIGINT UNSIGNED NOT NULL,
    snapshot BLOB NOT NULL,
    CHECK (account_id > 0),
    CHECK (OCTET_LENGTH(snapshot) IN (39,392))
) ENGINE=InnoDB;
DELIMITER //
CREATE TRIGGER dof100_rust_test_reject_update BEFORE UPDATE ON dof100_rust_characters
FOR EACH ROW
BEGIN
    IF NEW.character_id IN (15900) THEN
        SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'synthetic battle pass rollback fixture';
    END IF;
END//
DELIMITER ;
GRANT SELECT ON dof100_rust_test.dof100_rust_schema TO 'dof100_rust_test'@'localhost';
GRANT SELECT,INSERT,UPDATE ON dof100_rust_test.dof100_rust_characters TO 'dof100_rust_test'@'localhost';
GRANT SELECT,UPDATE ON dof100_rust_test.dof100_rust_battle_pass TO 'dof100_rust_test'@'localhost';
