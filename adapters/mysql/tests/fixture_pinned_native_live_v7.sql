-- Explicit independent native birth fixture schema v7, NOT a v1-v6 upgrade
-- or original C# storage. Use only a fresh isolated MySQL 8.4 Unix socket.
CREATE DATABASE dof100_rust_pinned_live_test;
CREATE USER 'dof100_rust_pinned_live_test'@'localhost' IDENTIFIED BY '__PASSWORD_HEX__';
USE dof100_rust_pinned_live_test;
CREATE TABLE pinned_live_schema (
    singleton TINYINT UNSIGNED PRIMARY KEY,
    schema_version INT UNSIGNED NOT NULL,
    rules_generation BIGINT UNSIGNED NOT NULL,
    marker BINARY(16) NOT NULL,
    CHECK (singleton=1),
    CHECK (schema_version=7),
    CHECK (rules_generation>0)
) ENGINE=InnoDB;
INSERT INTO pinned_live_schema VALUES (1,7,1,UNHEX('__MARKER_HEX__'));
CREATE TABLE pinned_live_realms (
    realm_id BIGINT UNSIGNED PRIMARY KEY,
    world_revision BIGINT UNSIGNED NOT NULL,
    next_id INT UNSIGNED NOT NULL,
    configured_max INT NOT NULL,
    name_mode TINYINT UNSIGNED NOT NULL,
    profile_id VARBINARY(128) NOT NULL,
    profile_hash BINARY(32) NOT NULL,
    CHECK (realm_id>0),
    CHECK (name_mode=3),
    CHECK (OCTET_LENGTH(profile_id) BETWEEN 1 AND 128),
    CHECK (next_id BETWEEN 1 AND 65536)
) ENGINE=InnoDB;
CREATE TABLE pinned_live_accounts (
    realm_id BIGINT UNSIGNED NOT NULL,
    owner_id BIGINT UNSIGNED NOT NULL,
    roster_revision BIGINT UNSIGNED NOT NULL,
    cera_amount INT NULL,
    wallet_revision BIGINT UNSIGNED NULL,
    PRIMARY KEY(realm_id,owner_id),
    FOREIGN KEY(realm_id) REFERENCES pinned_live_realms(realm_id),
    CHECK (owner_id>0),
    CHECK ((cera_amount IS NULL AND wallet_revision IS NULL) OR
           (cera_amount IS NOT NULL AND cera_amount>=0 AND wallet_revision IS NOT NULL))
) ENGINE=InnoDB;
CREATE TABLE pinned_live_roles (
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
    FOREIGN KEY(realm_id,owner_id) REFERENCES pinned_live_accounts(realm_id,owner_id),
    CHECK (role_id>0),
    CHECK (slot<50),
    CHECK (OCTET_LENGTH(raw_name) BETWEEN 1 AND 12),
    CHECK (OCTET_LENGTH(name_key) BETWEEN 4 AND 48 AND MOD(OCTET_LENGTH(name_key),4)=0),
    CHECK (job<16 AND branch<6),
    CHECK (OCTET_LENGTH(birth_payload) BETWEEN 1 AND 65535),
    CHECK (OCTET_LENGTH(live_payload) BETWEEN 1 AND 131072)
) ENGINE=InnoDB;
INSERT INTO pinned_live_realms VALUES
    (7001,8,100,32,3,'nnc1-dotnet10.0.16-linux-x64-icu78.2:9a96cd9bbc1ebe3b1b31db13c009b6f27a76f9cbd02fc533e0e7107bc2e7de38',UNHEX('9a96cd9bbc1ebe3b1b31db13c009b6f27a76f9cbd02fc533e0e7107bc2e7de38')),
    (7003,100,100,32,3,'nnc1-dotnet10.0.16-linux-x64-icu78.2:9a96cd9bbc1ebe3b1b31db13c009b6f27a76f9cbd02fc533e0e7107bc2e7de38',UNHEX('9a96cd9bbc1ebe3b1b31db13c009b6f27a76f9cbd02fc533e0e7107bc2e7de38')),
    -- Independent malformed admin-only test row: unsupported profile, no accounts.
    (7002,0,1,32,3,'unverified',UNHEX(REPEAT('00',32)));
INSERT INTO pinned_live_accounts VALUES
    (7001,1,10,0,7),
    (7001,2,20,2147483647,8),
    (7001,3,30,1500,9),
    (7001,4,40,NULL,NULL),
    (7001,5,50,123,10),
    (7003,1,10,0,7),
    (7003,2,20,2147483647,8),
    (7003,5,50,123,10);
-- Actual movement trigger: the role update occurs first; rejecting the
-- subsequent realm revision update must roll back that role update.
-- Owner 5 starts at revision 0 and may legitimately be born.
DELIMITER //
CREATE TRIGGER pinned_live_test_reject_world BEFORE UPDATE ON pinned_live_realms
FOR EACH ROW
BEGIN
    IF NEW.next_id=OLD.next_id AND EXISTS (
        SELECT 1 FROM pinned_live_roles
        WHERE realm_id=NEW.realm_id AND owner_id=5 AND role_revision>0
    ) THEN
        SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic live role update rollback fixture';
    END IF;
END//
DELIMITER ;
GRANT SELECT ON dof100_rust_pinned_live_test.pinned_live_schema TO 'dof100_rust_pinned_live_test'@'localhost';
GRANT SELECT,UPDATE (next_id,world_revision) ON dof100_rust_pinned_live_test.pinned_live_realms TO 'dof100_rust_pinned_live_test'@'localhost';
GRANT SELECT,UPDATE (roster_revision) ON dof100_rust_pinned_live_test.pinned_live_accounts TO 'dof100_rust_pinned_live_test'@'localhost';
GRANT SELECT,INSERT,UPDATE (role_revision,live_payload) ON dof100_rust_pinned_live_test.pinned_live_roles TO 'dof100_rust_pinned_live_test'@'localhost';
