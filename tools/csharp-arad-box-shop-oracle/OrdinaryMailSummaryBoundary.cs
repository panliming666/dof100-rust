// Actual source mailbox read-page boundary using the existing authenticated
// source fixture. Only isolated, controlled already-existing ordinary letters
// are prepared. This never sends, claims or delivers a production mail.
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;

internal static class OrdinaryMailSummaryBoundary
{
    private const int Letters = 43, Visible = 42, Summaries = 252;
    private static readonly long[] Materials = [3027, 3028, 3030, 3142, 3151, 3156];

    internal sealed record Fixture(CharRow Role, CharRow Sibling, CharRow Other,
        long Created, long Expiry, JsonArray Mails);

    private static void Need(bool condition)
    {
        if(!condition)throw new InvalidDataException("Original ordinary mail read boundary");
    }

    internal static Fixture Prepare(CharStore store,CharRow role,string owner,string otherOwner,string otherPassword)
    {
        Need(role.AccountId==owner&&store.Counts()==(1,1)&&
            Regex.IsMatch(otherOwner,"^fixture_[0-9a-f]{12}$")&&otherOwner!=owner&&
            Regex.IsMatch(otherPassword,"^[0-9a-f]{48}$"));
        var sibling=store.CreateCharacter(owner,"邮件边界同户",role.Job,1,CharStore.GetGrowType(role))
            ??throw new InvalidDataException("Original own sibling creation");
        Need(store.CreateAccount(otherOwner,otherPassword));
        var other=store.CreateCharacter(otherOwner,"邮件边界异户",role.Job,0,CharStore.GetGrowType(role))
            ??throw new InvalidDataException("Original independent fixture creation");
        const BindingFlags Flags=BindingFlags.Static|BindingFlags.NonPublic;
        var capacity=typeof(CharStore).GetMethod("StackCapacity",Flags)!;
        var voucher=typeof(CharStore).GetMethod("VoucherDays",Flags)!;
        var shared=typeof(CharStore).GetMethod("SharedStone",Flags)!;
        foreach(long item in Materials)
            Need(CharStore.CategoryRange(item).Start==121&&!CharStore.IsKnownEquipment(item)&&
                !CharStore.SeparateCopies(item)&&(long)capacity.Invoke(null,[item])!>=1&&
                (int)voucher.Invoke(null,[item])! ==0&&!(bool)shared.Invoke(null,[item])!);
        long created=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        long expiry=checked(created+100000);
        JsonNode Mail(int id,CharRow to,long time,bool empty=false)
        {
            return JsonSerializer.SerializeToNode(new {
                Id=(ulong)id, ToCharId=to.Id, ToAccount=to.AccountId, Sender="邮箱边界", Title="普通已有邮件",
                Body="已有附件显示", Gold=0, Cera=0,
                Items=empty?Array.Empty<object>():Materials.Select(item=>(object)new {
                    RawItem=(byte[]?)null, Transfer=(object?)null, ItemId=item, Count=1L, Claimed=false
                }).ToArray(),
                CreatedAt=time, ExpiresAt=expiry, Read=empty, Claimed=false, GoldClaimed=false, Saved=false
            })!;
        }
        var mails=new JsonArray();
        // More than 255 summaries although fewer than 50 letters. The
        // original whole-letter boundary leaves the 43rd letter waiting.
        for(int id=1;id<=Letters;id++)mails.Add(Mail(id,role,created-id));
        mails.Add(Mail(44,role,created-44,empty:true));
        // Newer isolated letters must not displace the actual owner's rows.
        mails.Add(Mail(45,sibling,created));
        mails.Add(Mail(46,other,created));
        Need(store.ReadNativeDocument("auction-mailbox")==null);
        // Existing isolated fixture document, not the mail delivery API.
        store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(new JsonObject{
            ["NextId"]=47,["Mails"]=mails.DeepClone(),["BotGoldPool"]=5000000000L
        }));
        return new(role,sibling,other,created,expiry,mails);
    }

    private static bool Key(byte[] frame,byte kind,ushort opcode)
        =>frame[0]==kind&&BitConverter.ToUInt16(frame,1)==opcode;

    private static JsonNode Document(CharStore store)
        =>JsonNode.Parse(store.ReadNativeDocument("auction-mailbox")!)!;

    private static string Dstr(BinaryReader r)
    {
        uint length=r.ReadUInt32();
        Need(length<=1024);
        var bytes=r.ReadBytes(checked((int)length));
        Need(bytes.Length==length);
        return Encoding.GetEncoding(54936).GetString(bytes);
    }

    private static long CheckPage(byte[][] frames,Fixture fixture,long before,long after)
    {
        Need(frames.Length==5&&Key(frames[0],1,96)&&Key(frames[1],0,97)&&Key(frames[2],0,99)&&
            Key(frames[3],0,488)&&Key(frames[4],0,488));
        Need(frames[0].Length==19&&frames[0][16]==1&&BitConverter.ToUInt16(frames[0],17)==2);
        Need(frames[2].Length==18&&BitConverter.ToUInt16(frames[2],16)==Letters);
        using var reader=new BinaryReader(new MemoryStream(frames[1],16,frames[1].Length-16,false));
        Need(reader.ReadByte()==Summaries&&reader.ReadByte()==0);
        long observed=0;
        for(int letter=1;letter<=Visible;letter++)
        for(int attachment=0;attachment<Materials.Length;attachment++)
        {
            Need(reader.ReadUInt64()==(ulong)(letter*1000+attachment+1)&&reader.ReadUInt32()==0&&
                Dstr(reader)=="邮箱边界"&&reader.ReadUInt32()==0&&reader.ReadUInt32()==Materials[attachment]);
            var summary=reader.ReadBytes(16);
            var row=reader.ReadBytes(153);
            Need(summary.Length==16&&row.Length==153&&summary[0]==1&&
                BitConverter.ToUInt32(summary,1)==1&&BitConverter.ToUInt32(row,2)==Materials[attachment]&&
                BitConverter.ToUInt32(row,6)==1);
            long actualTime=fixture.Expiry-reader.ReadUInt32();
            if(observed==0)observed=actualTime;
            Need(actualTime==observed&&observed>=before&&observed<=after&&
                reader.ReadUInt64()==(ulong)letter&&reader.ReadByte()==0);
        }
        Need(reader.ReadUInt16()==0&&reader.ReadUInt16()==Visible);
        for(int letter=1;letter<=Visible;letter++)
            Need(reader.ReadUInt64()==(ulong)letter&&reader.ReadUInt32()==0&&
                Dstr(reader)=="邮箱边界"&&Dstr(reader)=="已有附件显示"&&
                reader.ReadUInt32()==fixture.Created-letter&&reader.ReadUInt16()==1&&reader.ReadByte()==0);
        Need(reader.BaseStream.Position==reader.BaseStream.Length);
        for(int i=2;i<4;i++){
            using var notice=new BinaryReader(new MemoryStream(frames[i+1],16,frames[i+1].Length-16,false));
            Need(notice.ReadByte()==i&&
                Dstr(notice)=="邮箱 · 另有 1 封待领。领完本页的附件或余额，后面的信会自动显示。"&&
                notice.BaseStream.Position==notice.BaseStream.Length);
        }
        return observed;
    }

    internal static async Task ObserveAsync(CharStore store,GameServer game,Fixture fixture,string output,
        string sourceCommit,string rustCommit,Func<Task<NativeClient>> open,Func<object> capture)
    {
        string phase="select";
        try{
            Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
            using var client=await open();
            var setup=await client.Exchange(4,[0,0]);
            Need(setup.Any(f=>Key(f,1,4)&&f[16]==1)&&game.IsOnline(fixture.Role.Id)&&
                !game.IsOnline(fixture.Sibling.Id)&&!game.IsOnline(fixture.Other.Id));
            phase="existing-letters";
            var initial=Document(store);
            Need(JsonNode.DeepEquals(initial["Mails"],fixture.Mails));
            var physical=capture();
            var baseline=JsonSerializer.SerializeToNode(physical)!;
            long revision=baseline["Documents"]!.AsArray()
                .Single(d=>d!["Key"]!.GetValue<string>()=="auction-mailbox")!["Revision"]!.GetValue<long>();
            var cases=new List<object>();
            foreach(string name in new[]{"ordinary-summary-boundary","ordinary-summary-repeat"}){
                phase=name;
                long before=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                var frames=await client.Exchange(96,[]);
                long after=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                long observed=CheckPage(frames,fixture,before,after);
                Need(JsonNode.DeepEquals(baseline,JsonSerializer.SerializeToNode(capture()))&&
                    JsonNode.DeepEquals(initial,Document(store)));
                cases.Add(new{Name=name,Opcode=96,Body=Array.Empty<byte>(),Now=observed,Frames=frames,
                    Letters=Visible,Summaries,Outside=2,Waiting=1,Unread=Letters,DocumentRevision=revision});
            }
            phase="private-fixture";
            // Only the actual synthetic role records and ordinary inbox
            // document are needed by the independent native fixture.
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                SourceCommit=sourceCommit,RustCommit=rustCommit,OrdinaryMailSummaryBoundary=true,
                ControlledExistingLetters=true,Role=fixture.Role,Sibling=fixture.Sibling,Other=fixture.Other,
                Initial=initial,InitialRevision=revision,Cases=cases,Complete=true
            }));
            Console.WriteLine("CSHARP_ORDINARY_MAIL_SUMMARY_BOUNDARY_PASS cases=2 visible=42 summaries=252 outside=2 waiting=1 unread=43 unchanged=2");
        }catch{
            Console.WriteLine("CSHARP_ORDINARY_MAIL_SUMMARY_BOUNDARY_FAIL phase="+phase);
            throw;
        }
    }
}
