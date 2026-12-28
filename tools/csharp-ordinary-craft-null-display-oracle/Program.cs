// Fixed source-only display of an already held ordinary weapon record.
// No adjustment, item creation, ownership check, inventory save or network.
using FreshRoot;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Nodes;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const int Item=101011020;
void Need(bool condition){if(!condition)throw new InvalidDataException("Original existing craft display");}
Need(args.Length==0&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin&&CharStore.IsKnownEquipment(Item));
CharRow Detached(JsonObject craft)
{
    var state=new JsonObject{
        ["personal_cargo_expansion_stage"]=0,
        ["personal_cargo_items"]=new JsonArray(new JsonArray(0,Item,1),new JsonArray(3,1065,5)),
        ["equipment_craft"]=new JsonObject{["131072"]=craft}
    };
    return new CharRow(1,"ordinary-craft-display",0,"CraftDisplay",1,0,state.ToJsonString());
}
JsonObject Base()=>new(){["Item"]=Item,["Quality"]=70};
var empty=Base();empty["Myth"]="";empty["Gems"]="";
var baseline=Detached(empty);
var expected=Packets.PersonalCargo13(baseline);
Need(expected.Length>0);
int equivalent=0;
foreach(int mask in Enumerable.Range(0,9))
{
    // Three exact original string states: missing, empty, explicit null.
    // Explicit null comes only from the detached old-format input, never
    // from an actual crafting or inventory write.
    var craft=Base();
    void Field(string key,int variant)
    {
        if(variant==1)craft[key]="";
        if(variant==2)craft[key]=null;
    }
    Field("Myth",mask/3);Field("Gems",mask%3);
    var row=Detached(craft);
    string before=row.StateJson;
    var typed=CharStore.GetCraftState(row)[131072];
    Need(typed.Item==Item&&typed.Quality==70&&
        (mask/3==2?typed.Myth==null:typed.Myth=="")&&
        (mask%3==2?typed.Gems==null:typed.Gems=="")&&
        !MedalDaphne.HasSockets(typed.Gems!)&&typed.Myth?.Length!=10);
    Need(Packets.PersonalCargo13(row).SequenceEqual(expected)&&row.StateJson==before);
    equivalent++;
}
int invalid=0;
foreach(string field in new[]{"Myth","Gems"})
    foreach(JsonNode malformed in new JsonNode[]{JsonValue.Create(1)!,JsonValue.Create(true)!,new JsonArray(),new JsonObject()})
    {
        var craft=Base();craft[field]=malformed;
        var row=Detached(craft);
        string before=row.StateJson;
        bool rejected=false;
        try{_ = CharStore.GetCraftState(row);}
        catch(JsonException){rejected=true;}
        Need(rejected&&row.StateJson==before);
        invalid++;
    }
Need(equivalent==9&&invalid==8);
string digest=Convert.ToHexString(SHA256.HashData(expected)).ToLowerInvariant();
Console.WriteLine($"CSHARP_ORDINARY_CRAFT_NULL_DISPLAY_PURE_PASS equivalent={equivalent} invalid={invalid} known=1 readOnly=1 digest={digest}");
