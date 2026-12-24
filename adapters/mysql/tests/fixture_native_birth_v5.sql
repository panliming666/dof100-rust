-- Explicit independent native birth fixture schema v5, NOT a v1-v4 upgrade
-- or original C# storage. Use only a fresh isolated MySQL 8.4 Unix socket.
CREATE DATABASE dof100_rust_birth_test;
CREATE USER 'dof100_rust_birth_test'@'localhost' IDENTIFIED BY '__PASSWORD_HEX__';
USE dof100_rust_birth_test;
CREATE TABLE native_birth_schema (
    singleton TINYINT UNSIGNED PRIMARY KEY,
    schema_version INT UNSIGNED NOT NULL,
    rules_generation BIGINT UNSIGNED NOT NULL,
    marker BINARY(16) NOT NULL,
    CHECK (singleton=1),
    CHECK (schema_version=5),
    CHECK (rules_generation>0)
) ENGINE=InnoDB;
INSERT INTO native_birth_schema VALUES (1,5,1,UNHEX('__MARKER_HEX__'));
CREATE TABLE native_birth_realms (
    realm_id BIGINT UNSIGNED PRIMARY KEY,
    world_revision BIGINT UNSIGNED NOT NULL,
    next_id INT UNSIGNED NOT NULL,
    configured_max INT NOT NULL,
    CHECK (realm_id>0),
    CHECK (next_id BETWEEN 1 AND 65536)
) ENGINE=InnoDB;
CREATE TABLE native_birth_accounts (
    realm_id BIGINT UNSIGNED NOT NULL,
    owner_id BIGINT UNSIGNED NOT NULL,
    roster_revision BIGINT UNSIGNED NOT NULL,
    cera_amount INT NULL,
    wallet_revision BIGINT UNSIGNED NULL,
    PRIMARY KEY(realm_id,owner_id),
    FOREIGN KEY(realm_id) REFERENCES native_birth_realms(realm_id),
    CHECK (owner_id>0),
    CHECK ((cera_amount IS NULL AND wallet_revision IS NULL) OR
           (cera_amount IS NOT NULL AND cera_amount>=0 AND wallet_revision IS NOT NULL))
) ENGINE=InnoDB;
CREATE TABLE native_birth_roles (
    realm_id BIGINT UNSIGNED NOT NULL,
    role_id SMALLINT UNSIGNED NOT NULL,
    owner_id BIGINT UNSIGNED NOT NULL,
    slot TINYINT UNSIGNED NOT NULL,
    raw_name VARBINARY(12) NOT NULL,
    name_key VARBINARY(12) NOT NULL,
    job TINYINT UNSIGNED NOT NULL,
    branch TINYINT UNSIGNED NOT NULL,
    role_revision BIGINT UNSIGNED NOT NULL,
    payload BLOB NOT NULL,
    PRIMARY KEY(realm_id,role_id),
    UNIQUE KEY realm_name(realm_id,name_key),
    UNIQUE KEY owner_slot(realm_id,owner_id,slot),
    FOREIGN KEY(realm_id,owner_id) REFERENCES native_birth_accounts(realm_id,owner_id),
    CHECK (role_id>0),
    CHECK (slot<50),
    CHECK (OCTET_LENGTH(raw_name) BETWEEN 1 AND 12),
    CHECK (OCTET_LENGTH(name_key) BETWEEN 1 AND 12),
    CHECK (job<16 AND branch<6),
    CHECK (role_revision=0),
    CHECK (OCTET_LENGTH(payload) BETWEEN 1 AND 65535)
) ENGINE=InnoDB;
INSERT INTO native_birth_realms VALUES (1,8,100,32),(2,70,65534,32);
INSERT INTO native_birth_accounts VALUES
    (1,1,10,0,7),
    (1,2,20,1500,8),
    (1,3,30,2147483647,9),
    (1,4,40,NULL,NULL),
    (1,5,50,123,10),
    (2,1,20,2048,18),
    (2,2,21,0,19);
-- Fail after the role INSERT, when advancing the account revision.
DELIMITER //
CREATE TRIGGER native_birth_test_reject_update BEFORE UPDATE ON native_birth_accounts
FOR EACH ROW
BEGIN
    IF NEW.owner_id=5 THEN
        SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic native birth rollback fixture';
    END IF;
END//
DELIMITER ;
GRANT SELECT ON dof100_rust_birth_test.native_birth_schema TO 'dof100_rust_birth_test'@'localhost';
GRANT SELECT,UPDATE (next_id,world_revision) ON dof100_rust_birth_test.native_birth_realms TO 'dof100_rust_birth_test'@'localhost';
GRANT SELECT,UPDATE (roster_revision) ON dof100_rust_birth_test.native_birth_accounts TO 'dof100_rust_birth_test'@'localhost';
GRANT SELECT,INSERT ON dof100_rust_birth_test.native_birth_roles TO 'dof100_rust_birth_test'@'localhost';
