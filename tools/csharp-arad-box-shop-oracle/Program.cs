using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;
const string HistoricalPin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
bool disassemblyOnly=args.Length==2&&args[1]=="--ordinary-starter-disassembly";
bool quality81Only=args.Length==2&&args[1]=="--ordinary-quality81";
string Pin=(disassemblyOnly||quality81Only)?"fd72e69992bcdf9cf46257469944832420df8a28":HistoricalPin;
string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
bool assaultClosed=args.Length==2&&args[1]=="--assault-gift-closed";
bool mailOnly=args.Length==2&&args[1]=="--ordinary-mail-summary-boundary";
bool heldOnly=args.Length==2&&args[1]=="--ordinary-held-custody";
bool cargoToolsOnly=args.Length==2&&args[1]=="--ordinary-cargo-tools";
bool titleOnly=args.Length==2&&args[1]=="--ordinary-title-custody";
bool charmOnly=args.Length==2&&args[1]=="--ordinary-durable-charm-custody";
bool titleSortOnly=args.Length==2&&args[1]=="--ordinary-title-personal-sort";
bool cargoToolSortOnly=args.Length==2&&args[1]=="--ordinary-cargo-tool-personal-sort";
bool cargoMixedSortOnly=args.Length==2&&args[1]=="--ordinary-cargo-mixed-personal-sort";
bool cargoAllKnownMixedSortOnly=args.Length==2&&args[1]=="--ordinary-cargo-all-known-mixed-personal-sort";
bool cargoMaterialToolSortOnly=args.Length==2&&args[1]=="--ordinary-cargo-material-tool-sort";
bool cargoKnownMaterialToolSortOnly=args.Length==2&&args[1]=="--ordinary-cargo-known-material-tool-sort";
bool cargoKnownMaterialTitleSortOnly=args.Length==2&&args[1]=="--ordinary-cargo-known-material-title-sort";
bool durableCharmSortOnly=args.Length==2&&args[1]=="--ordinary-durable-charm-personal-sort";
bool knownMixedCharmSortOnly=args.Length==2&&args[1]=="--ordinary-known-mixed-charm-personal-sort";
bool durableCharmMaterialSortOnly=args.Length==2&&args[1]=="--ordinary-durable-charm-material-sort";
bool holdingOnly=args.Length==2&&args[1]=="--ordinary-cargo-tool-holding";
bool titleMainSortOnly=args.Length==2&&args[1]=="--ordinary-title-main-sort";
bool legacyCargoCapacityOnly=args.Length==2&&args[1]=="--ordinary-legacy-cargo-capacity";
bool avatarCraftOnly=args.Length==2&&args[1]=="--ordinary-avatar-c99";
bool dreamEightOnly=args.Length==2&&args[1]=="--ordinary-dream-eight";
bool weaponOnly=args.Length==2&&args[1]=="--ordinary-weapon-hero-power";
bool gearOnly=quality81Only||disassemblyOnly||weaponOnly||args.Length==2&&args[1]=="--ordinary-gear-hero-power";
bool closedOnly=assaultClosed||args.Length==2&&args[1]=="--acceleration-closed";
if((args.Length!=1&&!closedOnly&&!gearOnly&&!mailOnly&&!heldOnly&&!cargoToolsOnly&&!titleOnly&&!titleMainSortOnly&&!avatarCraftOnly&&!holdingOnly&&!titleSortOnly&&!charmOnly&&!legacyCargoCapacityOnly&&!dreamEightOnly&&!cargoToolSortOnly&&!cargoMixedSortOnly&&!cargoAllKnownMixedSortOnly&&!cargoMaterialToolSortOnly&&!cargoKnownMaterialToolSortOnly&&!cargoKnownMaterialTitleSortOnly&&!durableCharmSortOnly&&!knownMixedCharmSortOnly&&!durableCharmMaterialSortOnly)||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=Pin||!Regex.IsMatch(rust,"^[0-9a-f]{40}$"))throw new InvalidDataException("Pinned source and native commits required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("Dedicated database required");
var options=new MySqlConnectionStringBuilder(connection);
string dbUser=Environment.GetEnvironmentVariable("RUST_AUTH_TEST_USER")??"";
if(!Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")||options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=dbUser||
    !Regex.IsMatch(options.Database,"^dnf100_arad_box_shop_source_[0-9]+$"))throw new InvalidDataException("Dedicated local source DB");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;Directory.CreateDirectory(dir);
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidDataException("Generated synthetic identity required");
var viewer=Env("CN100_TEST_GAME_OWNER");
var owners=new[]{viewer};
var passwords=new[]{Env("CN100_TEST_GAME_PASSWORD")};
var identifiers=new[]{Env("CN100_TEST_GAME_MAC")};
if(!Regex.IsMatch(viewer,"^fixture_[0-9a-f]{12}$")||!Regex.IsMatch(passwords[0],"^[0-9a-f]{48}$")||!Regex.IsMatch(identifiers[0],"^[0-9a-f]{12}$"))
    throw new InvalidDataException("One generated source identity required");
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"arad-box-shop-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"arad-box-shop-source-world"));
if(store.Counts()!=(0,0))throw new InvalidDataException("Fresh isolated source");
for(int i=0;i<owners.Length;i++)if(!store.CreateAccount(owners[i],passwords[i]))throw new InvalidDataException("Original synthetic account creation");
// The new mode uses an original permitted normal creation choice only.
// The existing box-shop/closed modes retain their prior creation unchanged.
int creationJob=gearOnly?2:(avatarCraftOnly||dreamEightOnly)?0:9;
byte creationGrow=CharStore.NormalizeCareer(creationJob,1);
Exception CreationFailure(){
    if(gearOnly)Console.WriteLine("CSHARP_ARAD_GEAR_HERO_POWER_FAIL phase=ordinary-creation");
    if(dreamEightOnly)Console.WriteLine("CSHARP_ORDINARY_DREAM_EIGHT_FAIL phase=ordinary-creation");
    return new InvalidDataException("Original own low-level role");
}
if((gearOnly||avatarCraftOnly||dreamEightOnly)&&!SkillBranches.HasBranch(creationJob,creationGrow))throw CreationFailure();
var first=store.CreateCharacter(viewer,"冒险观者",creationJob,0,creationGrow)??throw CreationFailure();
// A test-only controlled historical preholding fixture, never a natural
// acquisition, actual account modification, production grant or qualification.
// Only the dedicated, empty, local source database above is eligible.
const uint ControlledWeapon=31001;
if(weaponOnly){
    bool ValidWeapon(CharRow row){
        var originalItemPower=typeof(AradRoster).GetMethod("ItemPower",
            System.Reflection.BindingFlags.Static|System.Reflection.BindingFlags.NonPublic)
            ??throw new InvalidOperationException();
        return row.Job==2&&row.Level==1&&CharStore.GetGrowType(row)==creationGrow&&
            CharStore.WornSlotForEquipment(ControlledWeapon)==11&&
            CharStore.IsKnownEquipment(ControlledWeapon)&&CharStore.SeparateCopies(ControlledWeapon)&&
            CharStore.VoucherDays(ControlledWeapon)==0&&EquipmentMetadata.Level(ControlledWeapon)==1&&
            EquipmentMetadata.Rarity(ControlledWeapon)==0&&RepairCatalog.MaxDurability((int)ControlledWeapon)==45&&
            WeaponRules.CanWear(row,ControlledWeapon,11,out int minimum)&&minimum==1&&
            (int)originalItemPower.Invoke(null,new object[]{ControlledWeapon})! == 6;
    }
    void FixtureNeed(bool condition){if(!condition)throw new InvalidDataException("Original controlled preholding observation");}
    try{
        // The exact same normal weapon catalog already covered by #88;
        // observe one previously verified ordinary row, never a new grant.
        string[] matching;
        using(var input=File.OpenRead(Path.Combine(Directory.GetCurrentDirectory(),
            "apps/native-host/resources/native-entry/ordinary-weapon-move-catalog.tsv.gz")))
        using(var zip=new System.IO.Compression.GZipStream(input,System.IO.Compression.CompressionMode.Decompress))
        using(var reader=new StreamReader(zip)){
            FixtureNeed(reader.ReadLine()=="schema=1"&&reader.ReadLine()=="source_commit="+Pin&&
                reader.ReadLine()=="item\tinternal\tlevel\tdurability\trarity\tjob_mask");
            var rows=new List<string>();
            while(reader.ReadLine() is {} line)
                if(line.StartsWith(ControlledWeapon.ToString()+"\t",StringComparison.Ordinal))rows.Add(line);
            matching=rows.ToArray();
        }
        FixtureNeed(matching.SequenceEqual(new[]{"31001\t11\t1\t45\t0\t36"})&&ValidWeapon(first));
        var original=CharStore.GetEquipment(first).ToArray();
        // Pre-existing identity and legitimate normal creation remain exact.
        var initialState=JsonNode.Parse(first.StateJson)!.AsObject();
        FixtureNeed(original.Count(e=>e.EquipSlot==11)==1&&
            !CharStore.GetInventory(first).Any(e=>e.ItemId==ControlledWeapon));
        foreach(string name in new[]{"equipment_craft","unsealed","change_ability","equipment_lock","inventory_locks","adventure_item_expiry"}){
            var value=initialState[name];
            FixtureNeed(value==null||value is JsonObject obj&&!obj.ContainsKey("65547"));
        }
        FixtureNeed(initialState["skill_switch_cn"]==null);
        var weapon=initialState["equipment"]!.AsArray().Single(e=>e![0]!.GetValue<int>()==11)!;
        weapon[1]=JsonValue.Create(ControlledWeapon);
        initialState["durability"]??=new JsonObject();
        initialState["durability"]!["65547"]=45;
        var replacement=first with{StateJson=initialState.ToJsonString()};
        using(var isolated=new MySqlConnection(connection)){
            isolated.Open();
            string previous;
            using(var read=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id AND account_id=@owner",isolated)){
                read.Parameters.AddWithValue("id",first.Id);read.Parameters.AddWithValue("owner",viewer);
                previous=(string)read.ExecuteScalar()!;
            }
            FixtureNeed(JsonSerializer.Deserialize<CharRow>(previous)==first);
            using(var write=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@record WHERE character_id=@id AND account_id=@owner AND snapshot_json=@previous",isolated)){
                write.Parameters.AddWithValue("record",JsonSerializer.Serialize(replacement));
                write.Parameters.AddWithValue("id",first.Id);write.Parameters.AddWithValue("owner",viewer);
                write.Parameters.AddWithValue("previous",previous);
                FixtureNeed(write.ExecuteNonQuery()==1);
            }
        }
        store=new CharStore(cfg,log,Path.Combine(dir,"arad-box-shop-source-world"));
        first=store.ListCharacters(viewer).Single();
        FixtureNeed(first==replacement&&ValidWeapon(first)&&
            CharStore.GetEquipment(first).OrderBy(e=>e.EquipSlot).SequenceEqual(
                original.Select(e=>e.EquipSlot==11?(e.EquipSlot,ControlledWeapon):e).OrderBy(e=>e.EquipSlot))&&
            CharStore.GetDurability(first).GetValueOrDefault(65547)==45);
    }catch{
        Console.WriteLine("CSHARP_ARAD_GEAR_HERO_POWER_FAIL phase=controlled-preheld");
        throw;
    }
}
// Exact controlled historical own ordinary gear/balance fixture. The
// original server supplies the held 31001 through AddInventoryItem; this is
// NOT natural acquisition. The tool is NOT preheld: actual C64 must pay the
// original wallet price and create it, before any original C81 request.
const uint QualityGear=31001;
const uint QualityTool=15;
const uint QualityProduct=100018;
int qualityTargetSlot=-1;
if(quality81Only){
    string phase="metadata";
    void Need(bool condition){if(!condition)throw new InvalidDataException("Original ordinary quality confirmation fixture");}
    try{
        Need(first.Job==2&&first.Level==1&&CharStore.GetGrowType(first)==1&&
            CharStore.GetInventory(first).All(r=>r.ItemId!=QualityGear&&r.ItemId!=QualityTool)&&CharStore.GetCera(first)==0&&
            EquipmentMetadata.Rarity(QualityGear)==0&&EquipmentMetadata.Level(QualityGear)==1&&
            CharStore.WornSlotForEquipment(QualityGear)==11&&CharStore.IsKnownEquipment(QualityGear)&&
            CharStore.SeparateCopies(QualityGear)&&CharStore.VoucherDays(QualityGear)==0&&
            RepairCatalog.MaxDurability((int)QualityGear)==45&&
            WeaponRules.CanWear(first,QualityGear,11,out int minimum)&&minimum==1&&
            !PcRoomRental.IsRental(QualityGear)&&!PrivilegeRentals.Contains(QualityGear)&&
            !GiftCatalog.IsNativeCharm(QualityGear));
        Need(EquipmentAdjustments.Data.Value.Quality.TryGetValue(QualityTool,out var qualityRule)&&
            qualityRule.Kind==0&&qualityRule.MinimumLevel==1&&
            qualityRule.MinimumPercent==-1&&qualityRule.MaximumPercent==-1&&
            qualityRule.MinimumItemLevel==0&&qualityRule.MaximumItemLevel==int.MaxValue&&
            qualityRule.Jobs.SequenceEqual(new[]{"[all]"})&&qualityRule.Parts.Length==0&&
            qualityRule.ExcludedRarities.Length==0&&qualityRule.RequiredRarity==-1&&
            EquipmentAdjustments.Allowed(first,QualityTool,QualityGear)&&
            FestivalSupplies.EventOf(QualityTool)==0&&CharStore.CategoryRange(QualityTool)==(65,120)&&
            !CharStore.SeparateCopies(QualityTool)&&CharStore.VoucherDays(QualityTool)==0);
        var offer=CashShopCatalog.Offers[QualityProduct];
        Need(offer.Item==QualityTool&&offer.Count==1&&offer.Cera==150);
        phase="controlled-balance";
        // Original transactional source setup, same prior wallet fixture
        // class as the existing stack-cash oracle. No Cera grant endpoint.
        var wallet=JsonNode.Parse(first.StateJson)!.AsObject();
        wallet["cera"]=150;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",
            System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic,null,
            [typeof(CharRow),typeof(string),typeof(int)],null)!;
        first=(CharRow?)commit.Invoke(store,[first,wallet.ToJsonString(),first.Level])
            ??throw new InvalidDataException("Original controlled wallet setup");
        Need(CharStore.GetCera(first)==150&&first.Level==1&&
            !CharStore.GetInventory(first).Any(r=>r.ItemId==QualityTool||r.ItemId==QualityGear));
        phase="controlled-gear";
        var held=store.AddInventoryItem(viewer,first.Id,QualityGear,1);
        Need(held.Row!=null&&held.IsNew&&held.NewCount==1&&held.Slot is >=9 and <=40);
        first=held.Row!;
        qualityTargetSlot=held.Slot;
        var own=store.FindCharacter(first.Id)!;
        Need(own.AccountId==viewer&&own.Id==first.Id&&CharStore.GetCera(own)==150&&
            CharStore.GetInventory(own).Count(r=>r.Slot==qualityTargetSlot&&r.ItemId==QualityGear&&r.Count==1)==1&&
            CharStore.GetDurability(own).GetValueOrDefault(qualityTargetSlot)==45&&
            !CharStore.GetInventory(own).Any(r=>r.ItemId==QualityTool)&&
            !CharStore.GetCraftState(own).ContainsKey(qualityTargetSlot)&&
            !CharStore.LockedInBag(own,qualityTargetSlot));
        first=own;
    }catch{
        Console.WriteLine("CSHARP_ORDINARY_QUALITY81_FAIL phase="+phase);
        throw;
    }
}
object Capture(){
    using var sql=new MySqlConnection(connection);sql.Open();
    string[] Rows(string query){using var cmd=new MySqlCommand(query,sql);using var reader=cmd.ExecuteReader();var values=new List<string>();while(reader.Read())values.Add(reader.GetString(0));return values.ToArray();}
    var accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id");
    var characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id");
    var documents=new List<object>();
    using(var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))
    using(var reader=cmd.ExecuteReader())while(reader.Read())documents.Add(new{Key=reader.GetString(0),Revision=reader.GetInt64(1),Raw=reader.GetString(2)});
    using var world=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql);using var w=world.ExecuteReader();
    if(!w.Read())throw new InvalidDataException("Original physical source snapshot");
    return new{Revision=w.GetInt64(0),Globals=w.GetString(1),Accounts=accounts,Characters=characters,Documents=documents.ToArray()};
}
OrdinaryMailSummaryBoundary.Fixture? mailFixture=null;
if(mailOnly){
    try{
        mailFixture=OrdinaryMailSummaryBoundary.Prepare(store,first,viewer,Env("CN100_TEST_GAME_OTHER_OWNER"),Env("CN100_TEST_GAME_OTHER_PASSWORD"));
    }catch{
        Console.WriteLine("CSHARP_ORDINARY_MAIL_SUMMARY_BOUNDARY_FAIL phase=prepare");
        throw;
    }
}
OrdinaryAvatarC99.Fixture? avatarCraftFixture=null;
if(avatarCraftOnly){
    avatarCraftFixture=OrdinaryAvatarC99.Prepare(store,first,viewer,Env("CN100_TEST_GAME_OTHER_OWNER"),
        Env("CN100_TEST_GAME_OTHER_PASSWORD"),connection);
    store=new CharStore(cfg,log,Path.Combine(dir,"arad-box-shop-source-world"));
    first=store.ListCharacters(viewer).Single(r=>r.Id==avatarCraftFixture.Role.Id);
    if(first!=avatarCraftFixture.Role){
        Console.WriteLine("CSHARP_ORDINARY_AVATAR_C99_FAIL phase=prepare-reload");
        throw new InvalidDataException("Original isolated preholding reload");
    }
}
OrdinaryHeldCustody.Fixture? heldFixture=null;
if(heldOnly){
    heldFixture=OrdinaryHeldCustody.Prepare(store,first,viewer,Env("CN100_TEST_GAME_OTHER_OWNER"),
        Env("CN100_TEST_GAME_OTHER_PASSWORD"),connection);
    store=new CharStore(cfg,log,Path.Combine(dir,"arad-box-shop-source-world"));
    first=store.ListCharacters(viewer).Single(r=>r.Id==heldFixture.Role.Id);
    if(first!=heldFixture.Role){
        Console.WriteLine("CSHARP_ORDINARY_HELD_CUSTODY_FAIL phase=prepare-reload");
        throw new InvalidDataException("Original isolated preholding reload");
    }
}
OrdinaryCargoTools.Fixture? cargoToolsFixture=null;
if(cargoToolsOnly){
    cargoToolsFixture=OrdinaryCargoTools.Prepare(store,first,viewer,Env("CN100_TEST_GAME_OTHER_OWNER"),
        Env("CN100_TEST_GAME_OTHER_PASSWORD"),connection);
    store=new CharStore(cfg,log,Path.Combine(dir,"arad-box-shop-source-world"));
    first=store.ListCharacters(viewer).Single(r=>r.Id==cargoToolsFixture.Role.Id);
    if(first!=cargoToolsFixture.Role){
        Console.WriteLine("CSHARP_ORDINARY_CARGO_TOOLS_FAIL phase=prepare-reload");
        throw new InvalidDataException("Original isolated preholding reload");
    }
}
OrdinaryTitleCustody.Fixture? titleFixture=null;
if(titleOnly){
    titleFixture=OrdinaryTitleCustody.Prepare(store,first,viewer,Env("CN100_TEST_GAME_OTHER_OWNER"),
        Env("CN100_TEST_GAME_OTHER_PASSWORD"),connection);
    store=new CharStore(cfg,log,Path.Combine(dir,"arad-box-shop-source-world"));
    first=store.ListCharacters(viewer).Single(r=>r.Id==titleFixture.Role.Id);
    if(first!=titleFixture.Role){
        Console.WriteLine("CSHARP_ORDINARY_TITLE_CUSTODY_FAIL phase=prepare-reload");
        throw new InvalidDataException("Original isolated title preholding reload");
    }
}
OrdinaryLegacyCargoCapacity.Fixture? legacyCargoCapacityFixture=null;
if(legacyCargoCapacityOnly){
    legacyCargoCapacityFixture=OrdinaryLegacyCargoCapacity.Prepare(store,first,viewer,Env("CN100_TEST_GAME_OTHER_OWNER"),
        Env("CN100_TEST_GAME_OTHER_PASSWORD"),connection);
    store=new CharStore(cfg,log,Path.Combine(dir,"arad-box-shop-source-world"));
    first=store.ListCharacters(viewer).Single(r=>r.Id==legacyCargoCapacityFixture.Role.Id);
    if(first!=legacyCargoCapacityFixture.Role){
        Console.WriteLine("CSHARP_ORDINARY_LEGACY_CARGO_CAPACITY_FAIL phase=prepare-reload");
        throw new InvalidDataException("Original isolated cargo capacity preholding reload");
    }
}
OrdinaryTitleMainSort.Fixture? titleMainSortFixture=null;
if(titleMainSortOnly){
    titleMainSortFixture=OrdinaryTitleMainSort.Prepare(store,first,viewer,Env("CN100_TEST_GAME_OTHER_OWNER"),
        Env("CN100_TEST_GAME_OTHER_PASSWORD"),connection);
    store=new CharStore(cfg,log,Path.Combine(dir,"arad-box-shop-source-world"));
    first=store.ListCharacters(viewer).Single(r=>r.Id==titleMainSortFixture.Role.Id);
    if(first!=titleMainSortFixture.Role){
        Console.WriteLine("CSHARP_ORDINARY_TITLE_MAIN_SORT_FAIL phase=prepare-reload");
        throw new InvalidDataException("Original isolated title main sort preholding reload");
    }
}
OrdinaryCargoToolHolding.Fixture? holdingFixture=null;
if(holdingOnly){
    holdingFixture=OrdinaryCargoToolHolding.Prepare(store,first,viewer,Env("CN100_TEST_GAME_OTHER_OWNER"),
        Env("CN100_TEST_GAME_OTHER_PASSWORD"),connection);
    store=new CharStore(cfg,log,Path.Combine(dir,"arad-box-shop-source-world"));
    first=store.ListCharacters(viewer).Single(r=>r.Id==holdingFixture.Role.Id);
    if(first!=holdingFixture.Role){
        Console.WriteLine("CSHARP_ORDINARY_CARGO_TOOL_HOLDING_FAIL phase=prepare-reload");
        throw new InvalidDataException("Original isolated held tool reload");
    }
}
OrdinaryCargoToolPersonalSort.Fixture? cargoToolSortFixture=null;
if(cargoToolSortOnly){
    cargoToolSortFixture=OrdinaryCargoToolPersonalSort.Prepare(store,first,viewer,Env("CN100_TEST_GAME_OTHER_OWNER"),
        Env("CN100_TEST_GAME_OTHER_PASSWORD"),connection);
    store=new CharStore(cfg,log,Path.Combine(dir,"arad-box-shop-source-world"));
    first=store.ListCharacters(viewer).Single(r=>r.Id==cargoToolSortFixture.Role.Id);
    if(first!=cargoToolSortFixture.Role){
        Console.WriteLine("CSHARP_ORDINARY_CARGO_TOOL_PERSONAL_SORT_FAIL phase=prepare-reload");
        throw new InvalidDataException("Original isolated cargo tool sort preholding reload");
    }
}
OrdinaryCargoMixedPersonalSort.Fixture? cargoMixedSortFixture=null;
if(cargoMixedSortOnly){
    cargoMixedSortFixture=OrdinaryCargoMixedPersonalSort.Prepare(store,first,viewer,Env("CN100_TEST_GAME_OTHER_OWNER"),
        Env("CN100_TEST_GAME_OTHER_PASSWORD"),connection);
    store=new CharStore(cfg,log,Path.Combine(dir,"arad-box-shop-source-world"));
    first=store.ListCharacters(viewer).Single(r=>r.Id==cargoMixedSortFixture.Role.Id);
    if(first!=cargoMixedSortFixture.Role){
        Console.WriteLine("CSHARP_ORDINARY_CARGO_MIXED_PERSONAL_SORT_FAIL phase=prepare-reload");
        throw new InvalidDataException("Original isolated cargo tool sort preholding reload");
    }
}
OrdinaryCargoAllKnownMixedPersonalSort.Fixture? cargoAllKnownMixedSortFixture=null;
if(cargoAllKnownMixedSortOnly){
    cargoAllKnownMixedSortFixture=OrdinaryCargoAllKnownMixedPersonalSort.Prepare(store,first,viewer,Env("CN100_TEST_GAME_OTHER_OWNER"),
        Env("CN100_TEST_GAME_OTHER_PASSWORD"),connection);
    store=new CharStore(cfg,log,Path.Combine(dir,"arad-box-shop-source-world"));
    first=store.ListCharacters(viewer).Single(r=>r.Id==cargoAllKnownMixedSortFixture.Role.Id);
    if(first!=cargoAllKnownMixedSortFixture.Role){
        Console.WriteLine("CSHARP_ORDINARY_CARGO_ALL_KNOWN_MIXED_PERSONAL_SORT_FAIL phase=prepare-reload");
        throw new InvalidDataException("Original isolated cargo tool sort preholding reload");
    }
}
OrdinaryCargoMaterialToolSort.Fixture? cargoMaterialToolSortFixture=null;
if(cargoMaterialToolSortOnly){
    cargoMaterialToolSortFixture=OrdinaryCargoMaterialToolSort.Prepare(store,first,viewer,Env("CN100_TEST_GAME_OTHER_OWNER"),
        Env("CN100_TEST_GAME_OTHER_PASSWORD"),connection);
    store=new CharStore(cfg,log,Path.Combine(dir,"arad-box-shop-source-world"));
    first=store.ListCharacters(viewer).Single(r=>r.Id==cargoMaterialToolSortFixture.Role.Id);
    if(first!=cargoMaterialToolSortFixture.Role){
        Console.WriteLine("CSHARP_ORDINARY_CARGO_MATERIAL_TOOL_SORT_FAIL phase=prepare-reload");
        throw new InvalidDataException("Original isolated cargo tool sort preholding reload");
    }
}
OrdinaryCargoKnownMaterialToolSort.Fixture? cargoKnownMaterialToolSortFixture=null;
if(cargoKnownMaterialToolSortOnly){
    cargoKnownMaterialToolSortFixture=OrdinaryCargoKnownMaterialToolSort.Prepare(store,first,viewer,Env("CN100_TEST_GAME_OTHER_OWNER"),
        Env("CN100_TEST_GAME_OTHER_PASSWORD"),connection);
    store=new CharStore(cfg,log,Path.Combine(dir,"arad-box-shop-source-world"));
    first=store.ListCharacters(viewer).Single(r=>r.Id==cargoKnownMaterialToolSortFixture.Role.Id);
    if(first!=cargoKnownMaterialToolSortFixture.Role){
        Console.WriteLine("CSHARP_ORDINARY_CARGO_KNOWN_MATERIAL_TOOL_SORT_FAIL phase=prepare-reload");
        throw new InvalidDataException("Original isolated cargo tool sort preholding reload");
    }
}
OrdinaryCargoKnownMaterialTitleSort.Fixture? cargoKnownMaterialTitleSortFixture=null;
if(cargoKnownMaterialTitleSortOnly){
    cargoKnownMaterialTitleSortFixture=OrdinaryCargoKnownMaterialTitleSort.Prepare(store,first,viewer,Env("CN100_TEST_GAME_OTHER_OWNER"),
        Env("CN100_TEST_GAME_OTHER_PASSWORD"),connection);
    store=new CharStore(cfg,log,Path.Combine(dir,"arad-box-shop-source-world"));
    first=store.ListCharacters(viewer).Single(r=>r.Id==cargoKnownMaterialTitleSortFixture.Role.Id);
    if(first!=cargoKnownMaterialTitleSortFixture.Role){
        Console.WriteLine("CSHARP_ORDINARY_CARGO_KNOWN_MATERIAL_TITLE_SORT_FAIL phase=prepare-reload");
        throw new InvalidDataException("Original isolated cargo tool sort preholding reload");
    }
}
OrdinaryDurableCharmPersonalSort.Fixture? durableCharmSortFixture=null;
if(durableCharmSortOnly){
    durableCharmSortFixture=OrdinaryDurableCharmPersonalSort.Prepare(store,first,viewer,Env("CN100_TEST_GAME_OTHER_OWNER"),
        Env("CN100_TEST_GAME_OTHER_PASSWORD"),connection);
    store=new CharStore(cfg,log,Path.Combine(dir,"arad-box-shop-source-world"));
    first=store.ListCharacters(viewer).Single(r=>r.Id==durableCharmSortFixture.Role.Id);
    if(first!=durableCharmSortFixture.Role){
        Console.WriteLine("CSHARP_ORDINARY_DURABLE_CHARM_PERSONAL_SORT_FAIL phase=prepare-reload");
        throw new InvalidDataException("Original isolated cargo tool sort preholding reload");
    }
}
OrdinaryKnownMixedCharmPersonalSort.Fixture? knownMixedCharmSortFixture=null;
if(knownMixedCharmSortOnly){
    knownMixedCharmSortFixture=OrdinaryKnownMixedCharmPersonalSort.Prepare(store,first,viewer,Env("CN100_TEST_GAME_OTHER_OWNER"),
        Env("CN100_TEST_GAME_OTHER_PASSWORD"),connection);
    store=new CharStore(cfg,log,Path.Combine(dir,"arad-box-shop-source-world"));
    first=store.ListCharacters(viewer).Single(r=>r.Id==knownMixedCharmSortFixture.Role.Id);
    if(first!=knownMixedCharmSortFixture.Role){
        Console.WriteLine("CSHARP_ORDINARY_KNOWN_MIXED_CHARM_PERSONAL_SORT_FAIL phase=prepare-reload");
        throw new InvalidDataException("Original isolated cargo tool sort preholding reload");
    }
}
OrdinaryDurableCharmMaterialSort.Fixture? durableCharmMaterialSortFixture=null;
if(durableCharmMaterialSortOnly){
    durableCharmMaterialSortFixture=OrdinaryDurableCharmMaterialSort.Prepare(store,first,viewer,Env("CN100_TEST_GAME_OTHER_OWNER"),
        Env("CN100_TEST_GAME_OTHER_PASSWORD"),connection);
    store=new CharStore(cfg,log,Path.Combine(dir,"arad-box-shop-source-world"));
    first=store.ListCharacters(viewer).Single(r=>r.Id==durableCharmMaterialSortFixture.Role.Id);
    if(first!=durableCharmMaterialSortFixture.Role){
        Console.WriteLine("CSHARP_ORDINARY_DURABLE_CHARM_MATERIAL_SORT_FAIL phase=prepare-reload");
        throw new InvalidDataException("Original isolated cargo tool sort preholding reload");
    }
}
OrdinaryTitlePersonalSort.Fixture? titleSortFixture=null;
if(titleSortOnly){
    titleSortFixture=OrdinaryTitlePersonalSort.Prepare(store,first,viewer,Env("CN100_TEST_GAME_OTHER_OWNER"),
        Env("CN100_TEST_GAME_OTHER_PASSWORD"),connection);
    store=new CharStore(cfg,log,Path.Combine(dir,"arad-box-shop-source-world"));
    first=store.ListCharacters(viewer).Single(r=>r.Id==titleSortFixture.Role.Id);
    if(first!=titleSortFixture.Role){
        Console.WriteLine("CSHARP_ORDINARY_TITLE_PERSONAL_SORT_FAIL phase=prepare-reload");
        throw new InvalidDataException("Original isolated title sort preholding reload");
    }
}
OrdinaryDurableCharmCustody.Fixture? charmFixture=null;
if(charmOnly){
    charmFixture=OrdinaryDurableCharmCustody.Prepare(store,first,viewer,Env("CN100_TEST_GAME_OTHER_OWNER"),
        Env("CN100_TEST_GAME_OTHER_PASSWORD"),connection);
    store=new CharStore(cfg,log,Path.Combine(dir,"arad-box-shop-source-world"));
    first=store.ListCharacters(viewer).Single(r=>r.Id==charmFixture.Role.Id);
    if(first!=charmFixture.Role){
        Console.WriteLine("CSHARP_ORDINARY_DURABLE_CHARM_CUSTODY_FAIL phase=prepare-reload");
        throw new InvalidDataException("Original isolated durable charm preholding reload");
    }
}
OrdinaryAvatarDreamEight.Fixture? dreamFixture=null;
if(dreamEightOnly){
    dreamFixture=OrdinaryAvatarDreamEight.Prepare(store,first,viewer,Env("CN100_TEST_GAME_OTHER_OWNER"),
        Env("CN100_TEST_GAME_OTHER_PASSWORD"),connection);
    store=new CharStore(cfg,log,Path.Combine(dir,"arad-box-shop-source-world"));
    first=store.ListCharacters(viewer).Single(r=>r.Id==dreamFixture.Role.Id);
    if(first!=dreamFixture.Role){
        Console.WriteLine("CSHARP_ORDINARY_DREAM_EIGHT_FAIL phase=prepare-reload");
        throw new InvalidDataException("Original isolated timed holding reload");
    }
}
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(cfg,store,log,pending);
var defaults=game.Activities.Read();
if((closedOnly||gearOnly||mailOnly||heldOnly||cargoToolsOnly||titleOnly||titleMainSortOnly||avatarCraftOnly||holdingOnly||titleSortOnly||charmOnly||legacyCargoCapacityOnly||dreamEightOnly||cargoToolSortOnly||cargoMixedSortOnly||cargoAllKnownMixedSortOnly||cargoMaterialToolSortOnly||cargoKnownMaterialToolSortOnly||cargoKnownMaterialTitleSortOnly||durableCharmSortOnly||knownMixedCharmSortOnly||durableCharmMaterialSortOnly)&&defaults.MasterEnabled)throw new InvalidDataException("Original default activity is not closed");
var settings=(closedOnly||gearOnly||mailOnly||heldOnly||cargoToolsOnly||titleOnly||titleMainSortOnly||avatarCraftOnly||holdingOnly||titleSortOnly||charmOnly||legacyCargoCapacityOnly||dreamEightOnly||cargoToolSortOnly||cargoMixedSortOnly||cargoAllKnownMixedSortOnly||cargoMaterialToolSortOnly||cargoKnownMaterialToolSortOnly||cargoKnownMaterialTitleSortOnly||durableCharmSortOnly||knownMixedCharmSortOnly||durableCharmMaterialSortOnly)?defaults:game.Activities.Update(defaults.Revision,true,defaults.Events.Select(e=>e with{Enabled=false}).ToArray());
var gameLoop=game.RunAsync(listener,stop.Token);
var entries=new List<object>();var steps=new List<object>();
static ushort Op(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
static bool Key(byte[] f,byte c,ushort op)=>f[0]==c&&Op(f)==op;
long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
async Task<NativeClient> Open(int index,string label){
    var owner=owners[index];long at=Now();
    byte[] authBody=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password=passwords[index],mac=identifiers[index]});
    byte[] reply;
    using(var http=new TcpClient()){
        await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);
        using var stream=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
        await stream.WriteAsync(Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {authBody.Length}\r\nConnection: close\r\n\r\n"),timeout.Token);
        await stream.WriteAsync(authBody,timeout.Token);using var memory=new MemoryStream();await stream.CopyToAsync(memory,timeout.Token);reply=memory.ToArray();
        if(!Encoding.UTF8.GetString(reply).StartsWith("HTTP/1.1 200 "))throw new InvalidDataException("Original HTTP login rejected");
    }
    var c=new NativeClient();await c.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
    using var welcomeTimeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    if(!Key(await c.Read(welcomeTimeout.Token),1,1))throw new InvalidDataException("Original welcome missing");
    await c.Send(585,new byte[8].Concat(Encoding.ASCII.GetBytes(identifiers[index])).ToArray(),welcomeTimeout.Token);
    var mid=new List<byte>();Wire.PutU32(mid,(uint)owner.Length);mid.AddRange(Encoding.ASCII.GetBytes(owner));mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    var login=await c.Exchange(1,mid.ToArray());if(!login.Any(f=>Key(f,1,1)&&f[16]==1))throw new InvalidDataException("Original actual TCP login");
    var roster=await c.Exchange(8,[]);if(!roster.Any(f=>Key(f,0,2)))throw new InvalidDataException("Original roster");
    entries.Add(new{Label=label,Account=owner,Index=index,Response=reply,Now=at});
    return c;
}


JsonNode Globals(object snapshot)=>JsonNode.Parse(JsonSerializer.SerializeToNode(snapshot)!["Globals"]!.GetValue<string>())!;
JsonNode Arad(JsonNode world)=>JsonNode.Parse(world["AdventureAccounts"]![viewer]!["AradState"]!.GetValue<string>())!;
void CheckHeroes(byte[] frame,byte region){
    if(!Key(frame,0,1880)||frame.Length<24)throw new InvalidDataException("Original owned hero region notification");
    int count=BitConverter.ToInt32(frame,20);
    if(count<=0||frame.Length!=24+69*count)throw new InvalidDataException("Original owned member list");
    for(int i=0;i<count;i++)if(frame[24+69*i]!=region)throw new InvalidDataException("Original owned member region not selected");
}
async Task Setup(NativeClient c,string label,ushort opcode,byte[] body){
    long at=Now();var frames=await c.Exchange(opcode,body);
    var selected=frames.Where(f=>Key(f,0,1880)).ToArray();
    if(opcode==4){
        if(!frames.Any(f=>Key(f,1,4)&&f[16]==1)||selected.Length!=1)throw new InvalidDataException("Original C4 hero display");
        CheckHeroes(selected[0],0);
    }
    steps.Add(new{Label=label,Opcode=opcode,Body=body,Now=at,Setup=true,Frames=selected});
}
async Task Exit(NativeClient client){
    using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    await client.Send(3,[0],timeout.Token);
    if(!Key(await client.Read(timeout.Token),1,3))throw new InvalidDataException("Original clean owner logout");
    client.Dispose();
    for(int i=0;i<100&&game.IsOnline(first.Id);i++)await Task.Delay(20);
    if(game.IsOnline(first.Id))throw new InvalidDataException("Original owner did not retire");
}
async Task AcquireOriginalGift(NativeClient c){
    await c.Exchange(4,[0,0]);await c.Exchange(1715,new byte[16]);
    var before=Globals(Capture());var state=Arad(before);
    var account=before["AdventureAccounts"]![viewer]!;
    if(state["TutorialGift"]!.GetValue<bool>()||account["Materials"]!["Ticket"]!.GetValue<int>()!=0)
        throw new InvalidDataException("Expected original unclaimed tutorial gift");
    var frames=await c.Exchange(1800,[0]);
    if(!frames.Any(f=>Key(f,1,1800)&&f[16]==1))throw new InvalidDataException("Actual original introduction gift failed");
    var after=Globals(Capture());var newState=Arad(after);
    var latest=after["AdventureAccounts"]![viewer]!;
    state["TutorialGift"]=true;
    if(!JsonNode.DeepEquals(state,newState)||latest["Materials"]!["Ticket"]!.GetValue<int>()!=10)
        throw new InvalidDataException("Actual original introduction receipt not exact");
    account["Materials"]!["Ticket"]=10;account["AradState"]=latest["AradState"]!.DeepClone();
    if(!JsonNode.DeepEquals(before,after))throw new InvalidDataException("Original gift changed unrelated account state");
}
const int Item=10316425;
byte[] Buy(int quantity)=>new byte[]{3}.Concat(BitConverter.GetBytes(Item)).Concat(BitConverter.GetBytes(quantity)).ToArray();
CharRow Role(object snap)=>JsonSerializer.Deserialize<CharRow>(JsonSerializer.SerializeToNode(snap)!["Characters"]![0]!.GetValue<string>())!;
int Count(CharRow row)=>checked((int)CharStore.GetInventory(row).Where(x=>x.ItemId==Item).Sum(x=>x.Count));
JsonNode Account(JsonNode world)=>world["AdventureAccounts"]![viewer]!;
void Sql(string query){using var sql=new MySqlConnection(connection);sql.Open();using var cmd=new MySqlCommand(query,sql);cmd.ExecuteNonQuery();}
byte[][] Scoped(byte[][] frames,ushort opcode)=>frames.Where(f=>Key(f,1,opcode)||f[0]==0&&Op(f) is 13 or 14 or 1331 or 1337 or 1763 or 1765 or 488 or 1878 or 1879 or 1880 or 1881 or 1882 or 1883 or 1884 or 1970 or 1969).ToArray();
async Task Case(NativeClient c,string label,string name,ushort opcode,byte[] body,bool success,int credit=0,bool fault=false){
    var before=Capture();var oldWorld=Globals(before);var oldAccount=Account(oldWorld);var oldRole=Role(before);
    if(store.AdventureChallenges(viewer,refreshRoster:false).Any(challenge=>challenge.Completed&&!challenge.Claimed))
        throw new InvalidDataException("Original pending challenge before "+name);
    var oldClaims=ChallengeLedger.Read(store.AdventureChallengeToken(viewer)).Claimed.Order().ToArray();
    long at=Now();byte[][] frames;
    if(fault)Sql("CREATE TRIGGER ordinary_box_shop_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated sealed purchase fault'");
    try{frames=Scoped(await c.Exchange(opcode,body),opcode);}
    finally{if(fault)Sql("DROP TRIGGER ordinary_box_shop_fault");}
    var after=Capture();var newWorld=Globals(after);var newAccount=Account(newWorld);var newRole=Role(after);
    var oldPhysical=JsonSerializer.SerializeToNode(before)!;var newPhysical=JsonSerializer.SerializeToNode(after)!;
    foreach(var key in new[]{"Accounts","Documents"})
        if(!JsonNode.DeepEquals(oldPhysical[key],newPhysical[key]))throw new InvalidDataException("Original unrelated physical state "+name);
    if(oldRole.Level!=1||newRole.Level!=1||oldRole.Id!=newRole.Id||oldRole.AccountId!=newRole.AccountId)
        throw new InvalidDataException("Original natural role changed "+name);
    if(store.AdventureChallenges(viewer,refreshRoster:false).Any(challenge=>challenge.Completed&&!challenge.Claimed))
        throw new InvalidDataException("Original pending challenge after "+name);
    if(!oldClaims.SequenceEqual(ChallengeLedger.Read(store.AdventureChallengeToken(viewer)).Claimed.Order()))
        throw new InvalidDataException("Original unexpected challenge reward "+name);
    if(!success){
        if(frames.Length!=3||!Key(frames[0],1,1406)||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,1,0})||
           frames.Skip(1).Any(f=>!Key(f,0,488))||!JsonNode.DeepEquals(oldPhysical,newPhysical))
            throw new InvalidDataException("Original rejected sealed purchase "+name);
    }else if(opcode==1805){
        var ack=frames.SingleOrDefault(f=>Key(f,1,1805));
        if(ack==null||ack.Length!=21||ack[16]!=1||BitConverter.ToInt32(ack,17)!=credit||
           newAccount["Coins"]!.GetValue<int>()-oldAccount["Coins"]!.GetValue<int>()!=credit||oldRole!=newRole)
            throw new InvalidDataException("Original natural coin receipt "+name);
        oldAccount["Coins"]=newAccount["Coins"]!.DeepClone();
        oldAccount["AradState"]=newAccount["AradState"]!.DeepClone();
        oldAccount["ChallengeState"]=newAccount["ChallengeState"]!.DeepClone();
        if(!JsonNode.DeepEquals(oldWorld,newWorld)||credit==0&&!JsonNode.DeepEquals(oldPhysical,newPhysical))
            throw new InvalidDataException("Original unrelated income state "+name);
    }else{
        var ack=frames.SingleOrDefault(f=>Key(f,1,1406));
        if(ack==null||ack.Length!=17||ack[16]!=1||!Key(frames[0],0,14)||
           !frames.Any(f=>Key(f,0,1331))||frames.Count(f=>Key(f,0,488))!=2||
           newPhysical["Revision"]!.GetValue<long>()-oldPhysical["Revision"]!.GetValue<long>()!=1)
            throw new InvalidDataException("Original sealed receipt order "+name);
        int bought=oldAccount["Purchases"]?[Item.ToString()]?.GetValue<int>()??0;
        if(newAccount["Purchases"]?[Item.ToString()]?.GetValue<int>()!=bought+1||
           oldAccount["Coins"]!.GetValue<int>()-newAccount["Coins"]!.GetValue<int>()!=60||
           Count(newRole)-Count(oldRole)!=1)
            throw new InvalidDataException("Original sealed purchase conservation "+name);
        var expected=JsonSerializer.SerializeToNode(oldRole)!;var actual=JsonSerializer.SerializeToNode(newRole)!;
        var oldState=JsonNode.Parse(oldRole.StateJson)!;var newState=JsonNode.Parse(newRole.StateJson)!;
        oldState["inventory"]=newState["inventory"]!.DeepClone();
        expected["StateJson"]=oldState.ToJsonString();actual["StateJson"]=newState.ToJsonString();
        if(!JsonNode.DeepEquals(oldState,newState))throw new InvalidDataException("Original unrelated role change "+name);
        expected["StateJson"]=actual["StateJson"]!.DeepClone();
        if(!JsonNode.DeepEquals(expected,actual))throw new InvalidDataException("Original unrelated role record "+name);
        oldAccount["Coins"]=newAccount["Coins"]!.DeepClone();
        oldAccount["Purchases"]=newAccount["Purchases"]!.DeepClone();
        if(!JsonNode.DeepEquals(oldWorld,newWorld))throw new InvalidDataException("Original unrelated purchase state "+name);
    }
    steps.Add(new{Label=label,Name=name,Opcode=opcode,Body=body,Now=at,Success=success,Frames=frames,Before=before,After=after,Fault=fault});
}
async Task ClosedReject(NativeClient client,string label,string name,ushort opcode,byte[] body){
    if(!game.IsOnline(first.Id))throw new InvalidDataException("Original current ordinary role missing");
    var before=Capture();long at=Now();
    var roleBefore=Role(before);
    var state=JsonNode.Parse(roleBefore.StateJson)!;
    if(roleBefore.Level!=1||state["blade_song"]!=null)throw new InvalidDataException("Original ordinary closed state missing");
    var account=Account(Globals(before));
    var arad=Arad(Globals(before));
    if(account["Coins"]!.GetValue<int>()!=0||arad["TutorialGift"]!.GetValue<bool>())
        throw new InvalidDataException("Original closed request had unrelated earned state");
    var frames=await client.Exchange(opcode,body);
    if(assaultClosed){
        byte[] rejection=opcode==1405?Packets.Fail(20):Packets.Fail(19).Concat(BitConverter.GetBytes(320u)).ToArray();
        if(frames.Length!=3||!Key(frames[0],1,opcode)||frames[0][15]!=0||
            !frames[0].AsSpan(16).SequenceEqual(rejection)||
            !Key(frames[1],0,488)||!Key(frames[2],0,488)||frames[1][15]!=0||frames[2][15]!=0||
            frames[1].Length<22||frames[2].Length!=frames[1].Length||frames[1][16]!=2||frames[2][16]!=3||
            !frames[1].AsSpan(17).SequenceEqual(frames[2].AsSpan(17)))
            throw new InvalidDataException("Original closed gift rejection mismatch");
    }else if(frames.Length!=1||!Key(frames[0],1,opcode)||frames[0][15]!=0||
        !frames[0].AsSpan(16).SequenceEqual(Packets.Fail(1)))
        throw new InvalidDataException("Original closed rejection mismatch");
    var after=Capture();
    if(!JsonNode.DeepEquals(JsonSerializer.SerializeToNode(before),JsonSerializer.SerializeToNode(after)))
        throw new InvalidDataException("Original closed request wrote state");
    steps.Add(new{Label=label,Name=name,Opcode=opcode,Body=body,Now=at,Before=before,After=after,Frames=frames});
}
try{
    if(legacyCargoCapacityOnly){
        await OrdinaryLegacyCargoCapacity.ObserveAsync(store,game,legacyCargoCapacityFixture!,output,Pin,rust,
            ()=>Open(0,"legacy-cargo-capacity"),Capture,Sql,Exit);
        return;
    }
    if(titleMainSortOnly){
        await OrdinaryTitleMainSort.ObserveAsync(store,game,titleMainSortFixture!,output,Pin,rust,
            ()=>Open(0,"title-main-sort"),Capture,Sql,Exit);
        return;
    }
    if(holdingOnly){
        await OrdinaryCargoToolHolding.ObserveAsync(store,game,holdingFixture!,output,Pin,rust,
            ()=>Open(0,"cargo-tool-holding"),Capture,Sql,Exit);
        return;
    }
    if(cargoToolSortOnly){
        await OrdinaryCargoToolPersonalSort.ObserveAsync(store,game,cargoToolSortFixture!,output,Pin,rust,
            ()=>Open(0,"cargo-tool-sort"),Capture,Sql,Exit);
        return;
    }
    if(cargoMixedSortOnly){
        await OrdinaryCargoMixedPersonalSort.ObserveAsync(store,game,cargoMixedSortFixture!,output,Pin,rust,
            ()=>Open(0,"cargo-mixed-sort"),Capture,Sql,Exit);
        return;
    }
    if(cargoAllKnownMixedSortOnly){
        await OrdinaryCargoAllKnownMixedPersonalSort.ObserveAsync(store,game,cargoAllKnownMixedSortFixture!,output,Pin,rust,
            ()=>Open(0,"cargo-all-known-mixed-sort"),Capture,Sql,Exit);
        return;
    }
    if(cargoMaterialToolSortOnly){
        await OrdinaryCargoMaterialToolSort.ObserveAsync(store,game,cargoMaterialToolSortFixture!,output,Pin,rust,
            ()=>Open(0,"cargo-material-tool-sort"),Capture,Sql,Exit);
        return;
    }
    if(cargoKnownMaterialToolSortOnly){
        await OrdinaryCargoKnownMaterialToolSort.ObserveAsync(store,game,cargoKnownMaterialToolSortFixture!,output,Pin,rust,
            ()=>Open(0,"cargo-known-material-tool-sort"),Capture,Sql,Exit);
        return;
    }
    if(cargoKnownMaterialTitleSortOnly){
        await OrdinaryCargoKnownMaterialTitleSort.ObserveAsync(store,game,cargoKnownMaterialTitleSortFixture!,output,Pin,rust,
            ()=>Open(0,"cargo-known-material-title-sort"),Capture,Sql,Exit);
        return;
    }
    if(durableCharmSortOnly){
        await OrdinaryDurableCharmPersonalSort.ObserveAsync(store,game,durableCharmSortFixture!,output,Pin,rust,
            ()=>Open(0,"durable-charm-sort"),Capture,Sql,Exit);
        return;
    }
    if(knownMixedCharmSortOnly){
        await OrdinaryKnownMixedCharmPersonalSort.ObserveAsync(store,game,knownMixedCharmSortFixture!,output,Pin,rust,
            ()=>Open(0,"known-mixed-charm-sort"),Capture,Sql,Exit);
        return;
    }
    if(durableCharmMaterialSortOnly){
        await OrdinaryDurableCharmMaterialSort.ObserveAsync(store,game,durableCharmMaterialSortFixture!,output,Pin,rust,
            ()=>Open(0,"durable-charm-material-sort"),Capture,Sql,Exit);
        return;
    }
    if(titleSortOnly){
        await OrdinaryTitlePersonalSort.ObserveAsync(store,game,titleSortFixture!,output,Pin,rust,
            ()=>Open(0,"title-sort"),Capture,Sql,Exit);
        return;
    }
    if(charmOnly){
        await OrdinaryDurableCharmCustody.ObserveAsync(store,game,charmFixture!,output,Pin,rust,
            ()=>Open(0,"durable-charm"),Capture,Sql,Exit);
        return;
    }
    if(titleOnly){
        await OrdinaryTitleCustody.ObserveAsync(store,game,titleFixture!,output,Pin,rust,
            ()=>Open(0,"title"),Capture,Sql,Exit);
        return;
    }
    if(cargoToolsOnly){
        await OrdinaryCargoTools.ObserveAsync(store,game,cargoToolsFixture!,output,Pin,rust,
            ()=>Open(0,"cargo-tools"),Capture,Sql,Exit);
        return;
    }
    if(avatarCraftOnly){
        await OrdinaryAvatarC99.ObserveAsync(store,game,avatarCraftFixture!,output,Pin,rust,
            ()=>Open(0,"avatar-c99"),Capture,Sql,Exit);
        return;
    }
    if(dreamEightOnly){
        await OrdinaryAvatarDreamEight.ObserveAsync(store,game,dreamFixture!,output,Pin,rust,
            ()=>Open(0,"dream-eight"),Capture,Sql,Exit);
        return;
    }
    if(heldOnly){
        await OrdinaryHeldCustody.ObserveAsync(store,game,heldFixture!,output,Pin,rust,
            ()=>Open(0,"held"),Capture,Sql,Exit);
        return;
    }
    if(mailOnly){
        await OrdinaryMailSummaryBoundary.ObserveAsync(store,game,mailFixture!,output,Pin,rust,
            ()=>Open(0,"mail"),Capture);
        return;
    }
    if(quality81Only){
        string phase="selection";
        void Need(bool condition){if(!condition)throw new InvalidDataException("Original ordinary quality confirmation observation");}
        JsonNode Snap(object value)=>JsonSerializer.SerializeToNode(value)!;
        long Rev(object value)=>Snap(value)["Revision"]!.GetValue<long>();
        long Held(CharRow row,long item)=>CharStore.GetInventory(row).Where(v=>v.ItemId==item).Sum(v=>v.Count);
        var online=(System.Collections.Concurrent.ConcurrentDictionary<int,GameSession>)typeof(GameServer)
            .GetField("_online",System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic)!.GetValue(game)!;
        byte[] Cart(uint product){var body=new byte[19];body[2]=1;BitConverter.GetBytes(product).CopyTo(body,7);return body;}
        byte[] Adjust(ushort target,uint item,uint material){var body=new byte[10];BitConverter.GetBytes(target).CopyTo(body,0);
            BitConverter.GetBytes(item).CopyTo(body,2);BitConverter.GetBytes(material).CopyTo(body,6);return body;}
        try{
            var initialQuality=Capture();
            using var current=await Open(0,"quality81");
            await Setup(current,"quality81",4,[0,0]);
            await Setup(current,"quality81",1715,new byte[16]);
            Need(online.TryGetValue(first.Id,out var actor)&&actor.Account==viewer&&actor.Selected?.Id==first.Id&&
                actor.Phase=="Town"&&actor.SpecialRunKind==0&&actor.SpecialRunPartyId==0&&!defaults.MasterEnabled);
            var beforePurchase=Capture();
            var old=store.FindCharacter(first.Id)!;
            Need(old.AccountId==viewer&&old.Job==2&&old.Level==1&&CharStore.GetCera(old)==150&&
                Held(old,QualityGear)==1&&Held(old,QualityTool)==0&&
                CharStore.GetInventory(old).Count(v=>v.Slot==qualityTargetSlot&&v.ItemId==QualityGear&&v.Count==1)==1);
            phase="paid-tool";
            var buy=Cart(QualityProduct);
            var paidFrames=await current.Exchange(64,buy);
            Need(paidFrames.Count(f=>Key(f,1,64)&&f[16]==1)==1);
            var paid=Capture();
            var payer=store.FindCharacter(first.Id)!;
            Need(CharStore.GetCera(payer)==0&&Held(payer,QualityTool)==1&&Held(payer,QualityGear)==1&&
                Rev(paid)==Rev(beforePurchase)+1&&CharStore.GetGold(old)==CharStore.GetGold(payer));
            var material=CharStore.GetInventory(payer).Single(v=>v.ItemId==QualityTool&&v.Count==1);
            Need(material.Slot!=qualityTargetSlot&&CharStore.AllowedBagPosition(payer,QualityTool,material.Slot)&&
                !CharStore.LockedInBag(payer,material.Slot)&&
                CharStore.GetInventory(payer).Where(v=>v.ItemId!=QualityTool).OrderBy(v=>v.Slot)
                    .SequenceEqual(CharStore.GetInventory(old).OrderBy(v=>v.Slot))&&
                !CharStore.GetCraftState(payer).ContainsKey(qualityTargetSlot)&&
                JsonNode.DeepEquals(Snap(beforePurchase)["Accounts"],Snap(paid)["Accounts"])&&
                JsonNode.DeepEquals(Snap(beforePurchase)["Documents"],Snap(paid)["Documents"]));
            steps.Add(new{Label="quality81",Name="paid-tool",Opcode=64,Body=buy,Before=beforePurchase,After=paid,Frames=paidFrames,Now=Now()});
            ushort targetSlot=checked((ushort)qualityTargetSlot),materialSlot=checked((ushort)material.Slot);
            var request=Adjust(targetSlot,QualityGear,materialSlot);
            var wrong=Adjust(targetSlot,QualityGear+1,materialSlot);
            phase="wrong-target";
            var wrongFrames=await current.Exchange(81,wrong);
            Need(wrongFrames.Length==1&&Key(wrongFrames[0],1,81)&&wrongFrames[0].AsSpan(16).SequenceEqual(new byte[]{0,19,0})&&
                JsonNode.DeepEquals(Snap(paid),Snap(Capture())));
            phase="quality-confirm";
            var frames=await current.Exchange(81,request);
            Need(frames.Length==3&&Key(frames[0],1,81)&&Key(frames[1],0,14)&&Key(frames[2],0,14));
            var ack=frames[0].AsSpan(16).ToArray();
            Need(ack.Length==9&&ack[0]==1&&BitConverter.ToUInt16(ack,1)==materialSlot&&
                BitConverter.ToUInt32(ack,3)==0&&BitConverter.ToUInt16(ack,7)==2);
            var after=Capture();
            var adjusted=store.FindCharacter(first.Id)!;
            var craft=CharStore.GetCraftState(adjusted).GetValueOrDefault(targetSlot);
            Need(craft!=null&&craft.Item==QualityGear);
            uint quality=craft!.Quality;
            // Exact source Kind0 RandomNumberGenerator.GetInt32(101);
            // no fixed roll or client-influenced selection.
            Need(quality==999999998u||quality is >=999999893u and <=999999992u);
            int percent=quality==999999998u?100:checked((int)(quality-999999893u));
            Need(percent is >=0 and <=100&&Held(adjusted,QualityTool)==0&&Held(adjusted,QualityGear)==1&&
                CharStore.GetCera(adjusted)==0&&CharStore.GetGold(adjusted)==CharStore.GetGold(payer)&&
                CharStore.GetDurability(adjusted).GetValueOrDefault(targetSlot)==45&&Rev(after)==Rev(paid)+1);
            phase="quality-wire";
            var updates=frames.Skip(1).ToArray();
            Need(updates.All(f=>f.Length==16+3+153&&f.AsSpan(16,3).SequenceEqual(new byte[]{0,1,0}))&&
                updates.Select(f=>BitConverter.ToUInt16(f,19)).SequenceEqual(new[]{targetSlot,materialSlot}.OrderBy(v=>v)));
            var itemFrame=updates.Single(f=>BitConverter.ToUInt16(f,19)==targetSlot);
            var consumedFrame=updates.Single(f=>BitConverter.ToUInt16(f,19)==materialSlot);
            Need(BitConverter.ToUInt32(itemFrame,21)==QualityGear&&BitConverter.ToUInt32(itemFrame,25)==quality&&
                BitConverter.ToUInt32(consumedFrame,21)==uint.MaxValue&&BitConverter.ToUInt32(consumedFrame,25)==0);
            phase="quality-physical";
            var rawBefore=Role(paid);var rawAfter=Role(after);
            var expectedState=JsonNode.Parse(rawBefore.StateJson)!.AsObject();
            var newState=JsonNode.Parse(rawAfter.StateJson)!.AsObject();
            var priorBag=expectedState["inventory"]!.AsArray();
            Need(priorBag.Remove(priorBag.Single(v=>v![0]!.GetValue<int>()==materialSlot)));
            expectedState["equipment_craft"]??=new JsonObject();
            expectedState["equipment_craft"]![targetSlot.ToString()]=JsonSerializer.SerializeToNode(new CharStore.CraftState(QualityGear) with{Quality=quality});
            Need(JsonNode.DeepEquals(expectedState,newState)&&
                (rawBefore with{StateJson=rawAfter.StateJson,FixedMaterialRevision=rawAfter.FixedMaterialRevision})==rawAfter&&
                JsonNode.DeepEquals(Globals(paid),Globals(after))&&
                JsonNode.DeepEquals(Snap(paid)["Accounts"],Snap(after)["Accounts"])&&
                JsonNode.DeepEquals(Snap(paid)["Documents"],Snap(after)["Documents"]));
            steps.Add(new{Label="quality81",Name="quality-confirm",Opcode=81,Body=request,Before=paid,After=after,Frames=frames,Now=Now()});
            phase="quality-repeat";
            var repeat=await current.Exchange(81,request);
            Need(repeat.Length==1&&Key(repeat[0],1,81)&&repeat[0].AsSpan(16).SequenceEqual(new byte[]{0,19,0})&&
                JsonNode.DeepEquals(Snap(after),Snap(Capture())));
            phase="quality-reconnect";
            await Exit(current);
            using var back=await Open(0,"quality81-reconnect");
            await Setup(back,"quality81-reconnect",4,[0,0]);await Setup(back,"quality81-reconnect",1715,new byte[16]);
            var resumed=Capture();
            var reloaded=store.FindCharacter(first.Id)!;
            Need(CharStore.GetCera(reloaded)==0&&Held(reloaded,QualityTool)==0&&Held(reloaded,QualityGear)==1&&
                CharStore.GetCraftState(reloaded).GetValueOrDefault(targetSlot)?.Quality==quality&&
                CharStore.GetDurability(reloaded).GetValueOrDefault(targetSlot)==45);
            var freshRepeat=await back.Exchange(81,request);
            Need(freshRepeat.Length==1&&Key(freshRepeat[0],1,81)&&freshRepeat[0].AsSpan(16).SequenceEqual(new byte[]{0,19,0})&&
                JsonNode.DeepEquals(Snap(resumed),Snap(Capture())));
            await Exit(back);
            phase="summary";
            var finalSettings=game.Activities.Read();
            Need(!finalSettings.MasterEnabled&&finalSettings.Revision==defaults.Revision&&finalSettings.Events.SequenceEqual(defaults.Events));
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,
                Initial=initialQuality,Settings=settings,Entries=entries,Steps=steps,OrdinaryQuality81=true,Complete=true,
                ControlledPriorGear=true,ControlledPriorBalance=true,Item=QualityGear,Tool=QualityTool,
                Product=QualityProduct,TargetSlot=targetSlot,MaterialSlot=materialSlot,Quality=quality,Percent=percent,
                Wrong=wrongFrames,Repeat=repeat,FreshRepeat=freshRepeat,Resumed=resumed}));
            Console.WriteLine("CSHARP_ORDINARY_QUALITY81_PASS controlled-gear=true controlled-balance=true C64-paid=true C81=true random-range=true wrong-zero=true repeat-zero=true reload=true");
            return;
        }catch{
            Console.WriteLine("CSHARP_ORDINARY_QUALITY81_FAIL phase="+phase);
            throw;
        }
    }
    if(disassemblyOnly){
        // One actual original job2/branch1 newborn's ordinary white shoulder.
        // No inventory/balance/quest/position seeding. Socket handlers own
        // every entry, move, unequip, disassembly and reconnect transition.
        string phase="initial";
        void Need(bool condition){if(!condition)throw new InvalidDataException("Original ordinary starter disassembly observation");}
        JsonNode Snap(object value)=>JsonSerializer.SerializeToNode(value)!;
        long Revision(object snapshot)=>Snap(snapshot)["Revision"]!.GetValue<long>();
        JsonNode Pool(object snapshot)=>Globals(snapshot)["AccountFixedMaterials"]![viewer]!;
        long[] Counts(object snapshot)=>Pool(snapshot)["Counts"]!.AsArray().Select(x=>x!.GetValue<long>()).ToArray();
        var online=(System.Collections.Concurrent.ConcurrentDictionary<int,GameSession>)typeof(GameServer)
            .GetField("_online",System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic)!.GetValue(game)!;
        const uint gear=14400;
        const int part=12;
        const uint cube=3037,soul=10100115;
        try{
            var initialDisassembly=Capture();
            var born=Role(initialDisassembly);
            Need(born.Id==first.Id&&born.AccountId==viewer&&born.Job==2&&born.Level==1&&
                CharStore.GetGrowType(born)==1&&CharStore.GetEquipment(born).Count(x=>x.EquipSlot==part&&x.ItemId==gear)==1&&
                !CharStore.GetInventory(born).Any(x=>x.ItemId==gear)&&
                EquipmentMetadata.Rarity(gear)==0&&EquipmentMetadata.Level(gear)==1&&
                RepairCatalog.MaxDurability((int)gear)==25&&CharStore.WornSlotForEquipment(gear)==part&&
                CharStore.IsKnownEquipment(gear)&&CharStore.SeparateCopies(gear)&&CharStore.VoucherDays(gear)==0&&
                !PcRoomRental.IsRental(gear)&&!PrivilegeRentals.Contains(gear)&&!GiftCatalog.IsNativeCharm(gear)&&
                EpicPieceCN.Material(gear)==0&&DisassemblyMaterials.SoulOf(gear,0)==soul);
            phase="ordinary-select";
            using var current=await Open(0,"starter-disassembly");
            await Setup(current,"starter-disassembly",4,[0,0]);
            await Setup(current,"starter-disassembly",1715,new byte[16]);
            Need(online.TryGetValue(born.Id,out var actor)&&actor.Selected?.Id==born.Id&&
                actor.Account==viewer&&actor.Phase=="Town");
            var beforeMove=Capture();
            var wearer=store.FindCharacter(born.Id)!;
            Need(wearer.Level==1&&CharStore.GetEquipment(wearer).Count(x=>x.EquipSlot==part&&x.ItemId==gear)==1);
            int destination=CharStore.FreeEquipmentSlot(wearer);
            Need(destination is >=9 and <=40&&!CharStore.GetInventory(wearer).Any(x=>x.Slot==destination));
            var move=OrdinaryWearFixture.Wear(3,checked((ushort)CharStore.ActorSlotForEquipSlot(part)),gear,0,ushort.MaxValue,0);
            phase="ordinary-unequip";
            var movedFrames=await current.Exchange(19,move);
            Need(movedFrames.Count(f=>Key(f,1,19)&&f[16]==1)==1);
            var moved=Capture();
            var holder=store.FindCharacter(born.Id)!;
            Need(CharStore.GetInventory(holder).Count(x=>x.Slot==destination&&x.ItemId==gear&&x.Count==1)==1&&
                !CharStore.GetEquipment(holder).Any(x=>x.EquipSlot==part)&&
                CharStore.GetEquipment(holder).OrderBy(x=>x.EquipSlot).SequenceEqual(
                    CharStore.GetEquipment(wearer).Where(x=>x.EquipSlot!=part).OrderBy(x=>x.EquipSlot)));
            steps.Add(new{Label="starter-disassembly",Name="ordinary-unequip",Opcode=19,Body=move,Before=beforeMove,After=moved,Frames=movedFrames,Now=Now()});
            phase="ordinary-town";
            // Same original ordinary Town40/1 area report as the existing
            // starter NPC11 witness. Observe actual session response, never
            // assign the town or mutate quest/level to make it succeed.
            byte[] area=[40,0,0,0,1,194,1,234,0,5];
            var beforeTown=Capture();
            var townFrames=await current.Exchange(36,area);
            Need(online.TryGetValue(born.Id,out actor)&&actor.Account==viewer&&actor.Selected?.Id==born.Id&&
                actor.Phase=="Town"&&actor.Town==40&&actor.Area==1);
            var town=Capture();
            steps.Add(new{Label="starter-disassembly",Name="ordinary-town",Opcode=36,Body=area,Before=beforeTown,After=town,Frames=townFrames,Now=Now()});
            phase="ordinary-preconditions";
            var old=store.FindCharacter(born.Id)!;
            var before=Capture();
            var counts=Counts(before);
            Need(counts.Length==12&&counts.All(x=>x==0)&&Pool(before)["Version"]!.GetValue<int>()==1&&
                !defaults.MasterEnabled&&game.Activities.Read().Revision==defaults.Revision&&
                CharStore.GetInventory(old).Count(x=>x.Slot==destination&&x.ItemId==gear&&x.Count==1)==1);
            var rawBefore=Role(before);
            var oldState=JsonNode.Parse(rawBefore.StateJson)!.AsObject();
            Need(!CharStore.GetInventory(rawBefore).Any(x=>x.ItemId==cube||x.ItemId==soul));
            foreach(string key in new[]{"equipment_lock","inventory_locks","sort_lock"})
                Need(oldState[key]==null||oldState[key] is JsonObject locks&&!locks.ContainsKey(destination.ToString()));
            Need(DisassemblyMaterials.Extra(0,1,false,Random.Shared)==0);
            ushort slot=checked((ushort)destination);
            byte[] request=[0,255,255,11,0,0,0,1,(byte)slot,(byte)(slot>>8)];
            byte[] repeatedSelection=[0,255,255,11,0,0,0,2,(byte)slot,(byte)(slot>>8),(byte)slot,(byte)(slot>>8)];
            phase="ordinary-invalid";
            var invalidFrames=await current.Exchange(26,repeatedSelection);
            Need(invalidFrames.Count(f=>Key(f,1,26)&&f.AsSpan(16).SequenceEqual(new byte[]{0,20,0}))==1&&
                JsonNode.DeepEquals(Snap(before),Snap(Capture())));
            phase="ordinary-disassembly";
            var frames=await current.Exchange(26,request);
            int ackIndex=Array.FindIndex(frames,f=>Key(f,1,26));
            Need(ackIndex>=0&&frames.Count(f=>Key(f,1,26))==1&&
                Array.FindIndex(frames,f=>Key(f,0,13))>ackIndex);
            var ack=frames[ackIndex].AsSpan(16).ToArray();
            Need(ack.Length==28&&ack[0]==1&&ack[1]==1&&BitConverter.ToUInt16(ack,2)==slot&&
                ack[4]==0&&BitConverter.ToUInt16(ack,5)==ushort.MaxValue&&ack[7]==2&&
                BitConverter.ToUInt16(ack,8)==367&&BitConverter.ToUInt32(ack,10)==cube&&
                BitConverter.ToUInt16(ack,18)==369&&BitConverter.ToUInt32(ack,20)==soul&&
                BitConverter.ToUInt32(ack,24)==1);
            long quantity=BitConverter.ToUInt32(ack,14);
            Need(quantity is >=5 and <=10);
            var after=Capture();
            var afterCounts=Counts(after);
            counts[4]=quantity;counts[6]=1;
            Need(afterCounts.SequenceEqual(counts)&&
                Pool(after)["Revision"]!.GetValue<long>()==Pool(before)["Revision"]!.GetValue<long>()+1&&
                Revision(after)==Revision(before)+1);
            phase="ordinary-physical";
            var rawAfter=Role(after);
            var next=store.FindCharacter(born.Id)!;
            var physical=JsonNode.Parse(rawAfter.StateJson)!.AsObject();
            var remaining=CharStore.GetInventory(next);
            Need(remaining.Count(x=>x.Slot==367&&x.ItemId==cube&&x.Count==quantity)==1&&
                remaining.Count(x=>x.Slot==369&&x.ItemId==soul&&x.Count==1)==1&&
                !remaining.Any(x=>x.Slot==destination||x.ItemId==gear)&&
                remaining.Where(x=>x.ItemId!=cube&&x.ItemId!=soul).OrderBy(x=>x.Slot).SequenceEqual(
                    CharStore.GetInventory(old).Where(x=>x.Slot!=destination).OrderBy(x=>x.Slot))&&
                CharStore.GetEquipment(next).OrderBy(x=>x.EquipSlot).SequenceEqual(CharStore.GetEquipment(old).OrderBy(x=>x.EquipSlot))&&
                CharStore.GetGold(next)==CharStore.GetGold(old)&&CharStore.GetCera(next)==CharStore.GetCera(old)&&
                !CharStore.GetInventory(rawAfter).Any(x=>x.ItemId==cube||x.ItemId==soul));
            // Physical state may only remove the actually consumed bag row
            // and its four original instance metadata positions.
            var oldInventory=oldState["inventory"]!.AsArray();
            var selected=oldInventory.Single(x=>x![0]!.GetValue<int>()==destination);
            Need(oldInventory.Remove(selected));
            foreach(string key in new[]{"unsealed","durability","equipment_craft","change_ability"})
                if(oldState[key] is JsonObject meta)meta.Remove(destination.ToString());
            Need(JsonNode.DeepEquals(oldState,physical)&&
                (rawBefore with{StateJson=rawAfter.StateJson,FixedMaterialRevision=rawAfter.FixedMaterialRevision})==rawAfter&&
                JsonNode.DeepEquals(Snap(before)["Accounts"],Snap(after)["Accounts"])&&
                JsonNode.DeepEquals(Snap(before)["Documents"],Snap(after)["Documents"]));
            var expectedGlobals=Globals(before);
            expectedGlobals["AccountFixedMaterials"]![viewer]=Pool(after).DeepClone();
            Need(JsonNode.DeepEquals(expectedGlobals,Globals(after)));
            steps.Add(new{Label="starter-disassembly",Name="ordinary-disassembly",Opcode=26,Body=request,Before=before,After=after,Frames=frames,Now=Now()});
            phase="ordinary-repeat";
            var repeat=await current.Exchange(26,request);
            Need(repeat.Count(f=>Key(f,1,26)&&f.AsSpan(16).SequenceEqual(new byte[]{0,20,0}))==1&&
                JsonNode.DeepEquals(Snap(after),Snap(Capture())));
            phase="ordinary-reconnect";
            await Exit(current);
            using var back=await Open(0,"starter-disassembly-reconnect");
            await Setup(back,"starter-disassembly-reconnect",4,[0,0]);
            await Setup(back,"starter-disassembly-reconnect",1715,new byte[16]);
            var resumed=Capture();
            var reloaded=store.FindCharacter(born.Id)!;
            Need(Counts(resumed).SequenceEqual(counts)&&Pool(resumed)["Revision"]!.GetValue<long>()==Pool(after)["Revision"]!.GetValue<long>()&&
                !CharStore.GetInventory(reloaded).Any(x=>x.ItemId==gear||x.Slot==destination)&&
                CharStore.GetInventory(reloaded).Count(x=>x.Slot==367&&x.ItemId==cube&&x.Count==quantity)==1&&
                CharStore.GetInventory(reloaded).Count(x=>x.Slot==369&&x.ItemId==soul&&x.Count==1)==1);
            await Exit(back);
            phase="ordinary-summary";
            var finalSettings=game.Activities.Read();
            Need(!finalSettings.MasterEnabled&&finalSettings.Revision==defaults.Revision&&finalSettings.Events.SequenceEqual(defaults.Events));
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,
                Initial=initialDisassembly,Settings=settings,Entries=entries,Steps=steps,OrdinaryStarterDisassembly=true,
                Complete=true,Item=gear,Destination=destination,Quantity=quantity,Invalid=invalidFrames,Repeat=repeat,Resumed=resumed}));
            Console.WriteLine("CSHARP_ORDINARY_STARTER_DISASSEMBLY_PASS source-created=true C19=true C36=true C26=true invalid-zero=true repeat-zero=true reload=true fixed-atomic=true");
            return;
        }catch{
            Console.WriteLine("CSHARP_ORDINARY_STARTER_DISASSEMBLY_FAIL phase="+phase);
            throw;
        }
    }
    if(gearOnly){
        string phase="initial";
        void Need(bool condition){if(!condition)throw new InvalidDataException("Original ordinary gear observation");}
        JsonNode Snapshot(object value)=>JsonSerializer.SerializeToNode(value)!;
        JsonObject OwnedHero(JsonNode state,int roleId){
            var rows=state["Roster"]!["Heroes"]!.AsArray()
                .Where(x=>x is JsonObject && x["Id"]!.GetValue<int>()==roleId).ToArray();
            Need(rows.Length==1);
            return rows[0]!.AsObject();
        }
        void SameExceptMove(JsonObject before,JsonObject after){
            foreach(string key in new[]{"inventory","equipment","durability","unsealed","equipment_craft","change_ability","skill_switch_cn"}){
                if(after.ContainsKey(key))before[key]=after[key]?.DeepClone();
                else before.Remove(key);
            }
            Need(JsonNode.DeepEquals(before,after));
        }
        try{
            var initialGear=Capture();
            using var current=await Open(0,"gear");
            phase="ordinary-select";
            await Setup(current,"gear",4,[0,0]);
            await Setup(current,"gear",1715,new byte[16]);
            phase="existing-owner-hero";
            var before=Capture();
            var prior=Role(before);
            var priorWorld=Globals(before);
            var oldArad=Arad(priorWorld);
            var hero=OwnedHero(oldArad,prior.Id);
            int priorPower=hero["BasePower"]!.GetValue<int>();
            var oldAccount=Account(priorWorld);
            // The original login and campaign dates have different epochs.
            // Observe the same real instant using both original formulas.
            var observedAt=DateTimeOffset.UtcNow;
            int loginDay=DateOnly.FromDateTime(observedAt.ToOffset(TimeSpan.FromHours(8)).AddHours(-6).Date).DayNumber;
            int campaignDay=checked((int)((observedAt.ToUnixTimeSeconds()+2*3600)/86400));
            Need(game.IsOnline(prior.Id)&&prior.Id==first.Id&&prior.AccountId==viewer&&prior.Level==1&&
                priorPower>0&&oldAccount["LoginDay"]!.GetValue<int>()==loginDay&&
                oldArad["Campaign"]!["Day"]!.GetValue<int>()==campaignDay&&
                oldArad["Campaign"]!["Week"]!.GetValue<int>()==campaignDay/7&&
                oldArad["Campaign"]!["Runs"] is JsonArray{Count:0}&&
                !oldArad["TutorialGift"]!.GetValue<bool>()&&oldAccount["Coins"]!.GetValue<int>()==0);
            phase="existing-created-worn";
            var created=Role(initialGear);
            var createdEquipment=CharStore.GetEquipment(created).ToArray();
            var equipment=CharStore.GetEquipment(prior).ToArray();
            Need(prior.Job==creationJob&&CharStore.GetGrowType(prior)==creationGrow);
            var existing=equipment.Where(e=>(weaponOnly?e.EquipSlot==11:e.EquipSlot is >=12 and <=16)&&e.ItemId>0&&
                createdEquipment.Any(x=>x.EquipSlot==e.EquipSlot&&x.ItemId==e.ItemId)).OrderBy(e=>e.EquipSlot).ToArray();
            Need(existing.Length>0);
            phase=weaponOnly?"ordinary-weapon-metadata":"ordinary-armor-metadata";
            // The existing independently verified #73 ordinary armor catalog
            // is only a test observation of an actual already worn item.
            var known=new Dictionary<long,(int Part,int Level,int Durability,int Rarity)>();
            using(var input=File.OpenRead(Path.Combine(Directory.GetCurrentDirectory(),
                weaponOnly?"apps/native-host/resources/native-entry/ordinary-weapon-move-catalog.tsv.gz":
                "apps/native-host/resources/native-entry/ordinary-armor-move-catalog.tsv.gz")))
            using(var zip=new System.IO.Compression.GZipStream(input,System.IO.Compression.CompressionMode.Decompress))
            using(var reader=new StreamReader(zip)){
                Need(reader.ReadLine()=="schema=1"&&reader.ReadLine()=="source_commit="+Pin&&
                    reader.ReadLine()==(weaponOnly?"item\tinternal\tlevel\tdurability\trarity\tjob_mask":"item\tinternal\tlevel\tdurability\trarity"));
                while(reader.ReadLine() is {} line){
                    var cells=line.Split('\t');
                    Need(cells.Length==(weaponOnly?6:5));
                    if(weaponOnly&&long.Parse(cells[0])==ControlledWeapon){
                        int mask=int.Parse(cells[5]);
                        Need(mask==36&&(mask&(1<<creationJob))!=0);
                    }
                    known.Add(long.Parse(cells[0]),(int.Parse(cells[1]),int.Parse(cells[2]),int.Parse(cells[3]),int.Parse(cells[4])));
                }
            }
            var legal=existing.Where(e=>known.TryGetValue(e.ItemId,out var meta)&&meta.Part==e.EquipSlot&&
                meta.Level<=prior.Level&&meta.Level==EquipmentMetadata.Level(e.ItemId)&&
                meta.Rarity==EquipmentMetadata.Rarity(e.ItemId)&&
                meta.Durability==RepairCatalog.MaxDurability(checked((int)e.ItemId))&&
                CharStore.WornSlotForEquipment(e.ItemId)==e.EquipSlot&&
                CharStore.IsKnownEquipment(e.ItemId)&&CharStore.SeparateCopies(e.ItemId)&&
                CharStore.VoucherDays(e.ItemId)==0&&
                WeaponRules.CanWear(prior,e.ItemId,e.EquipSlot,out int minimum)&&minimum<=prior.Level).ToArray();
            Need(legal.Length>0);
            phase="ordinary-positive-power";
            // Pure fixed-source lookup, not a creation or ownership operation.
            var originalItemPower=typeof(AradRoster).GetMethod("ItemPower",
                System.Reflection.BindingFlags.Static|System.Reflection.BindingFlags.NonPublic)
                ??throw new InvalidOperationException();
            var supported=legal.Select(e=>new{Equipment=e,Power=(int)originalItemPower.Invoke(null,
                new object[]{checked((uint)e.ItemId)})!}).Where(v=>v.Power>0).ToArray();
            Need(supported.Length>0);
            if(weaponOnly)Need(supported.Length==1&&supported[0].Equipment.ItemId==ControlledWeapon&&supported[0].Power==6);
            int part=supported[0].Equipment.EquipSlot;
            uint item=checked((uint)supported[0].Equipment.ItemId);
            int catalogPower=supported[0].Power;
            phase="ordinary-free-bag-space";
            var oldBag=CharStore.GetInventory(prior).ToArray();
            int destination=CharStore.FreeEquipmentSlot(prior);
            Need(destination>=3&&!oldBag.Any(x=>x.Slot==destination));
            var request=OrdinaryWearFixture.Wear(3,checked((ushort)CharStore.ActorSlotForEquipSlot(part)),item,0,ushort.MaxValue,0);
            phase="ordinary-unequip";
            long at=Now();
            var frames=await current.Exchange(19,request);
            int ack=Array.FindIndex(frames,f=>Key(f,1,19)&&f[16]==1);
            int members=Array.FindIndex(frames,f=>Key(f,0,1880));
            int presets=Array.FindIndex(frames,f=>Key(f,0,1879));
            Need(ack>=0&&members>ack&&presets==members+1&&presets==frames.Length-1&&
                frames.Count(f=>Key(f,0,1880))==1&&frames.Count(f=>Key(f,0,1879))==1&&
                (!weaponOnly||!frames.Any(f=>Key(f,0,1331))));
            CheckHeroes(frames[members],0);
            phase=weaponOnly?"own-weapon-conservation":"own-armor-conservation";
            var after=Capture();
            var next=Role(after);
            var nextWorld=Globals(after);
            var newArad=Arad(nextWorld);
            int nextPower=OwnedHero(newArad,prior.Id)["BasePower"]!.GetValue<int>();
            var bag=CharStore.GetInventory(next).ToArray();
            Need(next.Id==prior.Id&&next.AccountId==prior.AccountId&&
                (prior with{StateJson=next.StateJson})==next&&
                bag.Length==oldBag.Length+1&&bag.Count(x=>x.Slot==destination&&x.ItemId==item&&x.Count==1)==1&&
                bag.Where(x=>x.Slot!=destination).OrderBy(x=>x.Slot).SequenceEqual(oldBag.OrderBy(x=>x.Slot))&&
                CharStore.GetEquipment(next).OrderBy(e=>e.EquipSlot).SequenceEqual(
                    equipment.Where(e=>e.EquipSlot!=part).OrderBy(e=>e.EquipSlot)));
            SameExceptMove(JsonNode.Parse(prior.StateJson)!.AsObject(),JsonNode.Parse(next.StateJson)!.AsObject());
            if(weaponOnly){
                var durability=CharStore.GetDurability(prior);
                Need(durability.Remove(65547,out int max)&&max==45&&!durability.ContainsKey(destination));
                durability.Add(destination,max);
                Need(durability.OrderBy(p=>p.Key).SequenceEqual(CharStore.GetDurability(next).OrderBy(p=>p.Key)));
            }
            phase="single-derived-persist";
            Need(priorPower-nextPower==catalogPower&&AradRoster.HeroChanged(prior,next)&&
                Snapshot(after)["Revision"]!.GetValue<long>()-Snapshot(before)["Revision"]!.GetValue<long>()==2&&
                JsonNode.DeepEquals(Snapshot(before)["Accounts"],Snapshot(after)["Accounts"])&&
                JsonNode.DeepEquals(Snapshot(before)["Documents"],Snapshot(after)["Documents"]));
            hero["BasePower"]=nextPower;
            Need(JsonNode.DeepEquals(oldArad,newArad));
            oldAccount["AradState"]=Account(nextWorld)["AradState"]!.DeepClone();
            Need(JsonNode.DeepEquals(priorWorld,nextWorld));
            steps.Add(new{Label="gear",Name="ordinary-unequip",Opcode=19,Body=request,Now=at,
                Setup=false,Before=before,After=after,Frames=frames,PowerBefore=priorPower,PowerAfter=nextPower});

            phase="repeat-failure";
            at=Now();
            var denied=await current.Exchange(19,request);
            Need(denied.Any(f=>Key(f,1,19)&&f[16]==0)&&
                !denied.Any(f=>Key(f,1,19)&&f[16]==1||Key(f,0,1880)||Key(f,0,1879)||
                    weaponOnly&&Key(f,0,1331)));
            var repeated=Capture();
            Need(JsonNode.DeepEquals(Snapshot(after),Snapshot(repeated)));
            steps.Add(new{Label="gear",Name="ordinary-repeat",Opcode=19,Body=request,Now=at,
                Setup=false,Before=after,After=repeated,Frames=denied,PowerBefore=nextPower,PowerAfter=nextPower});
            if(weaponOnly){
                phase="ordinary-reequip";
                var equipRequest=OrdinaryWearFixture.Wear(0,checked((ushort)destination),item,3,
                    checked((ushort)CharStore.ActorSlotForEquipSlot(part)),0,1);
                at=Now();
                var equipFrames=await current.Exchange(19,equipRequest);
                int equipAck=Array.FindIndex(equipFrames,f=>Key(f,1,19)&&f[16]==1);
                int equipMembers=Array.FindIndex(equipFrames,f=>Key(f,0,1880));
                int equipPresets=Array.FindIndex(equipFrames,f=>Key(f,0,1879));
                Need(equipAck>=0&&equipMembers>equipAck&&equipPresets==equipMembers+1&&equipPresets==equipFrames.Length-1&&
                    equipFrames.Count(f=>Key(f,0,1880))==1&&equipFrames.Count(f=>Key(f,0,1879))==1&&
                    !equipFrames.Any(f=>Key(f,0,1331)));
                CheckHeroes(equipFrames[equipMembers],0);
                phase="own-weapon-return-conservation";
                var equipped=Capture();
                var restored=Role(equipped);
                var restoredWorld=Globals(equipped);
                var restoredArad=Arad(restoredWorld);
                int restoredPower=OwnedHero(restoredArad,prior.Id)["BasePower"]!.GetValue<int>();
                Need(restored.Id==prior.Id&&restored.AccountId==prior.AccountId&&
                    (prior with{StateJson=restored.StateJson})==restored&&
                    CharStore.GetInventory(restored).OrderBy(x=>x.Slot).SequenceEqual(oldBag.OrderBy(x=>x.Slot))&&
                    CharStore.GetEquipment(restored).OrderBy(x=>x.EquipSlot).SequenceEqual(equipment.OrderBy(x=>x.EquipSlot))&&
                    CharStore.GetDurability(restored).OrderBy(x=>x.Key).SequenceEqual(CharStore.GetDurability(prior).OrderBy(x=>x.Key)));
                SameExceptMove(JsonNode.Parse(prior.StateJson)!.AsObject(),JsonNode.Parse(restored.StateJson)!.AsObject());
                phase="return-derived-persist";
                Need(restoredPower-nextPower==catalogPower&&restoredPower==priorPower&&AradRoster.HeroChanged(next,restored)&&
                    Snapshot(equipped)["Revision"]!.GetValue<long>()-Snapshot(repeated)["Revision"]!.GetValue<long>()==2&&
                    JsonNode.DeepEquals(Snapshot(repeated)["Accounts"],Snapshot(equipped)["Accounts"])&&
                    JsonNode.DeepEquals(Snapshot(repeated)["Documents"],Snapshot(equipped)["Documents"]));
                var returnExpected=Arad(Globals(repeated));
                OwnedHero(returnExpected,prior.Id)["BasePower"]=restoredPower;
                Need(JsonNode.DeepEquals(returnExpected,restoredArad));
                var returnWorld=Globals(repeated);
                Account(returnWorld)["AradState"]=Account(restoredWorld)["AradState"]!.DeepClone();
                Need(JsonNode.DeepEquals(returnWorld,restoredWorld));
                steps.Add(new{Label="gear",Name="ordinary-reequip",Opcode=19,Body=equipRequest,Now=at,
                    Setup=false,Before=repeated,After=equipped,Frames=equipFrames,PowerBefore=nextPower,PowerAfter=restoredPower});
                phase="reequip-repeat-failure";
                at=Now();
                var refused=await current.Exchange(19,equipRequest);
                Need(refused.Any(f=>Key(f,1,19)&&f[16]==0)&&
                    !refused.Any(f=>Key(f,1,19)&&f[16]==1||Key(f,0,1880)||Key(f,0,1879)||Key(f,0,1331)));
                var refusedState=Capture();
                Need(JsonNode.DeepEquals(Snapshot(equipped),Snapshot(refusedState)));
                steps.Add(new{Label="gear",Name="ordinary-reequip-repeat",Opcode=19,Body=equipRequest,Now=at,
                    Setup=false,Before=equipped,After=refusedState,Frames=refused,PowerBefore=restoredPower,PowerAfter=restoredPower});
            }
            phase="private-summary";
            var finalSettings=game.Activities.Read();
            Need(!finalSettings.MasterEnabled&&finalSettings.Revision==defaults.Revision&&
                finalSettings.Events.SequenceEqual(defaults.Events));
            if(weaponOnly){
                File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                    SourceCommit=Pin,RustCommit=rust,Initial=initialGear,Settings=settings,Entries=entries,Steps=steps,
                    OrdinaryWeaponHeroPower=true,ControlledPreheld=true,Complete=true,Cases=4,Part=part,Item=item,Destination=destination,CatalogPower=catalogPower
                }));
                Console.WriteLine("CSHARP_ARAD_WEAPON_HERO_POWER_PASS cases=4 own-hero=1 controlled-preheld=1 moves=2 derived=2 reject=2");
            }else{
                File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                    SourceCommit=Pin,RustCommit=rust,Initial=initialGear,Settings=settings,Entries=entries,Steps=steps,
                    OrdinaryGearHeroPower=true,Complete=true,Cases=2,Part=part,Item=item,Destination=destination,CatalogPower=catalogPower
                }));
                Console.WriteLine("CSHARP_ARAD_GEAR_HERO_POWER_PASS cases=2 own-hero=1 unequip=1 derived=1 reject=1");
            }
            return;
        }catch{
            Console.WriteLine("CSHARP_ARAD_GEAR_HERO_POWER_FAIL phase="+phase);
            throw;
        }
    }
    if(closedOnly){
        var initialClosed=Capture();
        using(var current=await Open(0,"closed")){
            await Setup(current,"closed",4,[0,0]);await Setup(current,"closed",1715,new byte[16]);
            if(assaultClosed){
                var legacy=BitConverter.GetBytes(320u).Concat(new byte[4]).ToArray();
                await ClosedReject(current,"closed","native",1405,[]);
                await ClosedReject(current,"closed","legacy",680,legacy);
                await ClosedReject(current,"closed","repeat-native",1405,[]);
                await ClosedReject(current,"closed","repeat-legacy",680,legacy);
            }else{
                await ClosedReject(current,"closed","convert",1593,[1]);
                await ClosedReject(current,"closed","prompt",1594,[1,0]);
                await ClosedReject(current,"closed","guide",1594,[2,1]);
                await ClosedReject(current,"closed","repeat-convert",1593,[1]);
                await ClosedReject(current,"closed","repeat-prompt",1594,[1,0]);
            }
            await Exit(current);
        }
        steps.Add(new{Label="closed",Opcode=0,Body=Array.Empty<byte>(),Now=Now(),Disconnect=true});
        using(var current=await Open(0,"rejoin")){
            await Setup(current,"rejoin",4,[0,0]);await Setup(current,"rejoin",1715,new byte[16]);
            if(assaultClosed){
                await ClosedReject(current,"rejoin","rejoin-native",1405,[]);
                await ClosedReject(current,"rejoin","rejoin-legacy",680,BitConverter.GetBytes(320u).Concat(new byte[4]).ToArray());
            }else{
                await ClosedReject(current,"rejoin","rejoin-convert",1593,[1]);
                await ClosedReject(current,"rejoin","rejoin-guide",1594,[2,1]);
            }
        }
        int closedCases=steps.Count(s=>JsonSerializer.SerializeToElement(s).TryGetProperty("Before",out _));
        var finalSettings=game.Activities.Read();
        if(closedCases!=(assaultClosed?6:7)||finalSettings.MasterEnabled||finalSettings.Revision!=defaults.Revision||
            !finalSettings.Events.SequenceEqual(defaults.Events))
            throw new InvalidDataException("Original closed activity changed");
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
            SourceCommit=Pin,RustCommit=rust,Initial=initialClosed,Settings=settings,Entries=entries,Steps=steps,
            ClosedOnly=true,AssaultClosed=assaultClosed,Cases=closedCases,Complete=true
        }));
        Console.WriteLine(assaultClosed?
            "CSHARP_ASSAULT_GIFT_CLOSED_PASS cases=6 natural-owner=true no-write=true":
            "CSHARP_ACCELERATION_CLOSED_PASS cases=7 natural-owner=true no-write=true");
        return;
    }
    using(var prepared=await Open(0,"prepare")){await AcquireOriginalGift(prepared);await Exit(prepared);}
    entries.Clear();var initial=Capture();
    if(Role(initial).Level!=1||Count(Role(initial))!=0||Account(Globals(initial))["Coins"]!.GetValue<int>()!=0)
        throw new InvalidDataException("Original natural starting state");
    using var v=await Open(0,"viewer");
    await Setup(v,"viewer",4,[0,0]);await Setup(v,"viewer",1715,new byte[16]);
    await Case(v,"viewer","before-income",1406,Buy(1),false);
    await Case(v,"viewer","earned-naturally",1805,[],true,100);
    await Case(v,"viewer","zero-quantity",1406,Buy(0),false);
    await Case(v,"viewer","monthly-quantity",1406,Buy(11),false);
    await Case(v,"viewer","two-insufficient",1406,Buy(2),false);
    await Case(v,"viewer","atomic-fault",1406,Buy(1),false,fault:true);
    await Case(v,"viewer","purchase-sealed",1406,Buy(1),true);
    await Case(v,"viewer","repeat-insufficient",1406,Buy(1),false);
    await Exit(v);
    steps.Add(new{Label="viewer",Opcode=0,Body=Array.Empty<byte>(),Now=Now(),Disconnect=true});
    using var fresh=await Open(0,"fresh");
    await Setup(fresh,"fresh",4,[0,0]);await Setup(fresh,"fresh",1715,new byte[16]);
    await Case(fresh,"fresh","fresh-income-repeat",1805,[],true,0);
    await Case(fresh,"fresh","fresh-insufficient",1406,Buy(1),false);
    if(Count(Role(Capture()))!=1||Account(Globals(Capture()))["Coins"]!.GetValue<int>()!=40)
        throw new InvalidDataException("Original reselected sealed holding");
    int sourceCases=steps.Count(s=>JsonSerializer.SerializeToElement(s).TryGetProperty("Before",out _));
    if(sourceCases!=10)throw new InvalidDataException("Missing real sealed purchase cases");
    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Entries=entries,Steps=steps,GiftObtained=true,NaturalIncome=true,Cases=sourceCases,Complete=true}));
    Console.WriteLine("CSHARP_ARAD_BOX_SHOP_PASS cases=10 natural-income=true sealed-only=true");
}finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
sealed class NativeClient:IDisposable
{
    public TcpClient Client{get;}=new();
    ushort sequence;
    public async Task<byte[]> Read(CancellationToken token)=>await Wire.ReadServerFrameAsync(Client.GetStream(),token);
    public async Task Send(ushort opcode,byte[] body,CancellationToken token)
    {
        byte[] frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),opcode);
        BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);
        body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));
        await Client.GetStream().WriteAsync(frame,token);
    }
    public async Task<byte[][]> Exchange(ushort opcode,byte[] body)
    {
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(opcode,body,timeout.Token);await Send(637,[],timeout.Token);
        var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(timeout.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Source C637 barrier missing");
    }
    public async Task<byte[][]> Probe()
    {
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(637,[],timeout.Token);
        var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(timeout.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Source probe barrier missing");
    }
    public void Dispose(){Client.Dispose();}
}
