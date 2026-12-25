-- Explicit native account material fixture schema v19, NOT an earlier schema upgrade
-- or original C# storage. Use only a fresh isolated MySQL 8.4 Unix socket.
CREATE DATABASE dof100_rust_pinned_full_combat_test;
CREATE USER 'dof100_rust_full_combat_test'@'localhost' IDENTIFIED BY '__PASSWORD_HEX__';
USE dof100_rust_pinned_full_combat_test;
CREATE TABLE pinned_skill_schema (
    singleton TINYINT UNSIGNED PRIMARY KEY,
    schema_version INT UNSIGNED NOT NULL,
    rules_generation BIGINT UNSIGNED NOT NULL,
    marker BINARY(16) NOT NULL,
    CHECK (singleton=1),
    CHECK (schema_version=19),
    CHECK (rules_generation>0)
) ENGINE=InnoDB;
INSERT INTO pinned_skill_schema VALUES (1,19,1,UNHEX('__MARKER_HEX__'));
CREATE TABLE pinned_skill_realms (
    realm_id BIGINT UNSIGNED PRIMARY KEY,
    world_revision BIGINT UNSIGNED NOT NULL,
    next_id INT UNSIGNED NOT NULL,
    configured_max INT NOT NULL,
    name_mode TINYINT UNSIGNED NOT NULL,
    shared_document_state TINYINT UNSIGNED NOT NULL,
    entry_legacy_policy TINYINT UNSIGNED NOT NULL,
    content_stage TINYINT UNSIGNED NOT NULL,
    stage_revision BIGINT UNSIGNED NOT NULL,
    CHECK (content_stage=100 AND stage_revision=0),
    CHECK (entry_legacy_policy IN (0,1)),
    profile_id VARBINARY(128) NOT NULL,
    profile_hash BINARY(32) NOT NULL,
    CHECK (realm_id>0),
    CHECK (name_mode=15),
    CHECK (shared_document_state IN (0,1)),
    CHECK (OCTET_LENGTH(profile_id) BETWEEN 1 AND 128),
    CHECK (next_id BETWEEN 1 AND 65536)
) ENGINE=InnoDB;
CREATE TABLE pinned_skill_accounts (
    realm_id BIGINT UNSIGNED NOT NULL,
    owner_id BIGINT UNSIGNED NOT NULL,
    roster_revision BIGINT UNSIGNED NOT NULL,
    cera_amount INT NULL,
    wallet_revision BIGINT UNSIGNED NULL,
    entry_flags_revision BIGINT UNSIGNED NOT NULL,
    entry_account_payload VARBINARY(512) NOT NULL,
    material_revision BIGINT UNSIGNED NOT NULL,
    material_3033 INT UNSIGNED NOT NULL CHECK (material_3033<=2147483647),
    material_3034 INT UNSIGNED NOT NULL CHECK (material_3034<=2147483647),
    material_3035 INT UNSIGNED NOT NULL CHECK (material_3035<=2147483647),
    material_3036 INT UNSIGNED NOT NULL CHECK (material_3036<=2147483647),
    material_3037 INT UNSIGNED NOT NULL CHECK (material_3037<=2147483647),
    material_3262 INT UNSIGNED NOT NULL CHECK (material_3262<=2147483647),
    material_10100115 INT UNSIGNED NOT NULL CHECK (material_10100115<=2147483647),
    material_10100116 INT UNSIGNED NOT NULL CHECK (material_10100116<=2147483647),
    material_10099773 INT UNSIGNED NOT NULL CHECK (material_10099773<=2147483647),
    material_10099774 INT UNSIGNED NOT NULL CHECK (material_10099774<=2147483647),
    material_10099775 INT UNSIGNED NOT NULL CHECK (material_10099775<=2147483647),
    material_10158124 INT UNSIGNED NOT NULL CHECK (material_10158124<=2147483647),
    CHECK (OCTET_LENGTH(entry_account_payload) BETWEEN 1 AND 512),
    PRIMARY KEY(realm_id,owner_id),
    FOREIGN KEY(realm_id) REFERENCES pinned_skill_realms(realm_id),
    CHECK (owner_id>0),
    CHECK ((cera_amount IS NULL AND wallet_revision IS NULL) OR
           (cera_amount IS NOT NULL AND cera_amount>=0 AND wallet_revision IS NOT NULL))
) ENGINE=InnoDB;
CREATE TABLE pinned_skill_roles (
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
    entry_revision BIGINT UNSIGNED NOT NULL,
    entry_payload VARBINARY(512) NOT NULL,
    CHECK (OCTET_LENGTH(entry_payload) BETWEEN 1 AND 512),
    PRIMARY KEY(realm_id,role_id),
    UNIQUE KEY realm_name(realm_id,name_key),
    UNIQUE KEY owner_slot(realm_id,owner_id,slot),
    FOREIGN KEY(realm_id,owner_id) REFERENCES pinned_skill_accounts(realm_id,owner_id),
    CHECK (role_id>0),
    CHECK (slot<50),
    CHECK (OCTET_LENGTH(raw_name) BETWEEN 1 AND 12),
    CHECK (OCTET_LENGTH(name_key) BETWEEN 4 AND 48 AND MOD(OCTET_LENGTH(name_key),4)=0),
    CHECK (job<16 AND branch<6),
    CHECK (OCTET_LENGTH(birth_payload) BETWEEN 1 AND 65535),
    CHECK (OCTET_LENGTH(live_payload) BETWEEN 1 AND 131072)
) ENGINE=InnoDB;
CREATE TABLE pinned_skill_documents (
    realm_id BIGINT UNSIGNED NOT NULL,
    document_key VARCHAR(128) CHARACTER SET ascii COLLATE ascii_bin NOT NULL,
    revision BIGINT NOT NULL,
    payload LONGTEXT CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL,
    PRIMARY KEY(realm_id,document_key),
    FOREIGN KEY(realm_id) REFERENCES pinned_skill_realms(realm_id),
    CHECK (document_key='auction-mailbox'),
    CHECK (revision>=1),
    CHECK (OCTET_LENGTH(payload) BETWEEN 1 AND 4096),
    CHECK (JSON_VALID(payload))
) ENGINE=InnoDB;

INSERT INTO pinned_skill_realms VALUES
    (19001,100,100,32,15,0,1,100,0,'nnc1-dotnet10.0.16-linux-x64-icu78.2:9a96cd9bbc1ebe3b1b31db13c009b6f27a76f9cbd02fc533e0e7107bc2e7de38',UNHEX('9a96cd9bbc1ebe3b1b31db13c009b6f27a76f9cbd02fc533e0e7107bc2e7de38'));
INSERT INTO pinned_skill_accounts VALUES
    (19001,1,10,0,7,0,UNHEX('4e454131394a0000000000000100000000000000000000000000000000010000f79ebc13'),0,0,0,0,0,0,0,0,0,0,0,0,0),
    (19001,5,50,2147483647,10,0,UNHEX('4e454131394a0000000000000500000000000000000000000000000000010000ae75515d'),0,0,0,0,0,0,0,0,0,0,0,0,0),
    (19001,6,60,0,8,0,UNHEX('4e454131394a00000000000006000000000000000000000000000000000100006438f8f2'),0,0,0,0,0,0,0,0,0,0,0,0,0),
    (19001,7,70,0,9,0,UNHEX('4e454131394a000000000000070000000000000000000000000000000001000022039f97'),0,0,0,0,0,0,0,0,0,0,0,0,0),
    (19001,8,80,0,9,0,UNHEX('4e454131394a0000000000000800000000000000000000000000000000010000037300eb'),0,0,0,0,0,0,0,0,0,0,0,0,0);
-- Actual XP or independent wear transaction rollback after its role write,
-- before realm publication. Owner6 retains prior XP; owner7 retains paid role.
DELIMITER //
CREATE TRIGGER pinned_skill_first_wear_rollback BEFORE UPDATE ON pinned_skill_realms
FOR EACH ROW
BEGIN
    IF NEW.realm_id=19001 AND NEW.world_revision=OLD.world_revision+1 AND EXISTS (
        SELECT 1 FROM pinned_skill_roles WHERE realm_id=NEW.realm_id AND ((owner_id=6 AND role_revision=28) OR (owner_id=7 AND role_revision=27) OR (owner_id=8 AND role_revision=55))
    ) THEN
        SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated full combat rollback';
    END IF;
END//
DELIMITER ;
GRANT SELECT ON dof100_rust_pinned_full_combat_test.pinned_skill_schema TO 'dof100_rust_full_combat_test'@'localhost';
GRANT SELECT,UPDATE (next_id,world_revision,shared_document_state) ON dof100_rust_pinned_full_combat_test.pinned_skill_realms TO 'dof100_rust_full_combat_test'@'localhost';
GRANT SELECT,UPDATE (roster_revision) ON dof100_rust_pinned_full_combat_test.pinned_skill_accounts TO 'dof100_rust_full_combat_test'@'localhost';
GRANT SELECT,INSERT,UPDATE (role_revision,live_payload,entry_revision,entry_payload) ON dof100_rust_pinned_full_combat_test.pinned_skill_roles TO 'dof100_rust_full_combat_test'@'localhost';
GRANT SELECT,INSERT,UPDATE (revision,payload) ON dof100_rust_pinned_full_combat_test.pinned_skill_documents TO 'dof100_rust_full_combat_test'@'localhost';
