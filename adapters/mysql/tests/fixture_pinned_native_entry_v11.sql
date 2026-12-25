-- Explicit independent native birth fixture schema v11, NOT a v1-v10 upgrade
-- or original C# storage. Use only a fresh isolated MySQL 8.4 Unix socket.
CREATE DATABASE dof100_rust_pinned_entry_test;
CREATE USER 'dof100_rust_pinned_entry_test'@'localhost' IDENTIFIED BY '__PASSWORD_HEX__';
USE dof100_rust_pinned_entry_test;
CREATE TABLE pinned_skill_schema (
    singleton TINYINT UNSIGNED PRIMARY KEY,
    schema_version INT UNSIGNED NOT NULL,
    rules_generation BIGINT UNSIGNED NOT NULL,
    marker BINARY(16) NOT NULL,
    CHECK (singleton=1),
    CHECK (schema_version=11),
    CHECK (rules_generation>0)
) ENGINE=InnoDB;
INSERT INTO pinned_skill_schema VALUES (1,11,1,UNHEX('__MARKER_HEX__'));
CREATE TABLE pinned_skill_realms (
    realm_id BIGINT UNSIGNED PRIMARY KEY,
    world_revision BIGINT UNSIGNED NOT NULL,
    next_id INT UNSIGNED NOT NULL,
    configured_max INT NOT NULL,
    name_mode TINYINT UNSIGNED NOT NULL,
    shared_document_state TINYINT UNSIGNED NOT NULL,
    entry_legacy_policy TINYINT UNSIGNED NOT NULL,
    CHECK (entry_legacy_policy IN (0,1)),
    profile_id VARBINARY(128) NOT NULL,
    profile_hash BINARY(32) NOT NULL,
    CHECK (realm_id>0),
    CHECK (name_mode=7),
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
    (11001,100,100,32,7,0,1,'nnc1-dotnet10.0.16-linux-x64-icu78.2:9a96cd9bbc1ebe3b1b31db13c009b6f27a76f9cbd02fc533e0e7107bc2e7de38',UNHEX('9a96cd9bbc1ebe3b1b31db13c009b6f27a76f9cbd02fc533e0e7107bc2e7de38')),
    (11002,1,100,32,7,1,0,'nnc1-dotnet10.0.16-linux-x64-icu78.2:9a96cd9bbc1ebe3b1b31db13c009b6f27a76f9cbd02fc533e0e7107bc2e7de38',UNHEX('9a96cd9bbc1ebe3b1b31db13c009b6f27a76f9cbd02fc533e0e7107bc2e7de38')),
    (11003,1,100,32,7,1,1,'nnc1-dotnet10.0.16-linux-x64-icu78.2:9a96cd9bbc1ebe3b1b31db13c009b6f27a76f9cbd02fc533e0e7107bc2e7de38',UNHEX('9a96cd9bbc1ebe3b1b31db13c009b6f27a76f9cbd02fc533e0e7107bc2e7de38')),
    (11004,1,100,32,7,1,1,'nnc1-dotnet10.0.16-linux-x64-icu78.2:9a96cd9bbc1ebe3b1b31db13c009b6f27a76f9cbd02fc533e0e7107bc2e7de38',UNHEX('9a96cd9bbc1ebe3b1b31db13c009b6f27a76f9cbd02fc533e0e7107bc2e7de38')),
    (11005,1,100,32,7,1,1,'nnc1-dotnet10.0.16-linux-x64-icu78.2:9a96cd9bbc1ebe3b1b31db13c009b6f27a76f9cbd02fc533e0e7107bc2e7de38',UNHEX('9a96cd9bbc1ebe3b1b31db13c009b6f27a76f9cbd02fc533e0e7107bc2e7de38'));
-- Account flags are actually provisioned once as exact identity-bound NEA1
-- closed fresh payload, not inferred later from any tutorial role.
INSERT INTO pinned_skill_accounts VALUES
    (11001,1,10,0,7,0,UNHEX('4e454131f92a000000000000010000000000000000000000000000000001000088aa77ba')),
    (11001,2,20,2147483647,8,0,UNHEX('4e454131f92a000000000000020000000000000000000000000000000001000042e7de15')),
    (11001,5,50,123,10,0,UNHEX('4e454131f92a0000000000000500000000000000000000000000000000010000d1419af4')),
    (11001,6,60,77,11,0,UNHEX('4e454131f92a00000000000006000000000000000000000000000000000100001b0c335b')),
    (11001,7,70,88,12,0,UNHEX('4e454131f92a00000000000007000000000000000000000000000000000100005d37543e')),
    (11002,1,1,0,1,0,UNHEX('4e454131fa2a0000000000000100000000000000000000000000000000010000afada9b8')),
    (11003,1,1,0,1,0,UNHEX('00')),
    (11004,1,1,0,1,1,UNHEX('4e454131fc2a00000000000001000000000000000100000000000000000100008eefb026')),
    (11005,1,1,0,1,0,UNHEX('4e454131fd2a0000000000000100000000000000000000000000000000000000cb3462bd'));
-- Invalid-past-policy/account fixtures are admin-seeded only. Main fresh
-- realm must bootstrap through the actual typed shared-document transaction.
INSERT INTO pinned_skill_documents VALUES
    (11002,'auction-mailbox',1,'{"NextId":1,"Listings":[],"Bids":[],"History":[],"Mails":[],"GmDeliveries":{},"StoryCardDeliveries":[],"DevilHelperDeliveries":{},"Level100Deliveries":[],"BladeSongDeliveries":{},"AssaultGiftDays":{},"Festivals":{},"BotGoldPool":5000000000,"BotDailySpent":0,"BotDailyDate":"","BotListedCount":0,"BotBoughtCount":0}'),
    (11003,'auction-mailbox',1,'{"NextId":1,"Listings":[],"Bids":[],"History":[],"Mails":[],"GmDeliveries":{},"StoryCardDeliveries":[],"DevilHelperDeliveries":{},"Level100Deliveries":[],"BladeSongDeliveries":{},"AssaultGiftDays":{},"Festivals":{},"BotGoldPool":5000000000,"BotDailySpent":0,"BotDailyDate":"","BotListedCount":0,"BotBoughtCount":0}'),
    (11004,'auction-mailbox',1,'{"NextId":1,"Listings":[],"Bids":[],"History":[],"Mails":[],"GmDeliveries":{},"StoryCardDeliveries":[],"DevilHelperDeliveries":{},"Level100Deliveries":[],"BladeSongDeliveries":{},"AssaultGiftDays":{},"Festivals":{},"BotGoldPool":5000000000,"BotDailySpent":0,"BotDailyDate":"","BotListedCount":0,"BotBoughtCount":0}'),
    (11005,'auction-mailbox',1,'{"NextId":1,"Listings":[],"Bids":[],"History":[],"Mails":[],"GmDeliveries":{},"StoryCardDeliveries":[],"DevilHelperDeliveries":{},"Level100Deliveries":[],"BladeSongDeliveries":{},"AssaultGiftDays":{},"Festivals":{},"BotGoldPool":5000000000,"BotDailySpent":0,"BotDailyDate":"","BotListedCount":0,"BotBoughtCount":0}');

DELIMITER //
-- True C5 rollback after INSERT+account update, before new world publish.
CREATE TRIGGER pinned_skill_test_reject_world BEFORE UPDATE ON pinned_skill_realms
FOR EACH ROW
BEGIN
    IF NEW.realm_id=11001 AND NEW.next_id<>OLD.next_id AND EXISTS (
        SELECT 1 FROM pinned_skill_roles WHERE realm_id=NEW.realm_id AND owner_id=6
    ) THEN
        SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic entry birth rollback fixture';
    END IF;
END//
-- Actual admin-only corruption injection; full locked readback must reject
-- malformed role entry bytes before returning a successful birth commit.
CREATE TRIGGER pinned_skill_test_corrupt_entry BEFORE INSERT ON pinned_skill_roles
FOR EACH ROW
BEGIN
    IF NEW.realm_id=11001 AND NEW.owner_id=7 THEN
        SET NEW.entry_payload=UNHEX('00');
    END IF;
END//
DELIMITER ;
GRANT SELECT ON dof100_rust_pinned_entry_test.pinned_skill_schema TO 'dof100_rust_pinned_entry_test'@'localhost';
GRANT SELECT,UPDATE (next_id,world_revision,shared_document_state) ON dof100_rust_pinned_entry_test.pinned_skill_realms TO 'dof100_rust_pinned_entry_test'@'localhost';
GRANT SELECT,UPDATE (roster_revision) ON dof100_rust_pinned_entry_test.pinned_skill_accounts TO 'dof100_rust_pinned_entry_test'@'localhost';
GRANT SELECT,INSERT,UPDATE (role_revision,live_payload) ON dof100_rust_pinned_entry_test.pinned_skill_roles TO 'dof100_rust_pinned_entry_test'@'localhost';
GRANT SELECT,INSERT,UPDATE (revision,payload) ON dof100_rust_pinned_entry_test.pinned_skill_documents TO 'dof100_rust_pinned_entry_test'@'localhost';
