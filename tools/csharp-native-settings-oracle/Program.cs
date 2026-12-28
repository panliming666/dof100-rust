using System.Buffers.Binary;
using System.Text.Json;
using FreshRoot;

// Exercise only the pinned source's real immutable settings planner and
// display methods. All inputs are synthetic account preferences; no live
// accounts, external services, or client authorization mechanisms are used.
if(args.Length!=1)throw new ArgumentException("explicit output path required");
var cases=new List<object>();
var prior=new NativeGameOptions();
byte[] Counted(byte[] values,byte? prefix=null){
    int offset=prefix.HasValue?1:0;
    var body=new byte[offset+4+values.Length];
    if(prefix.HasValue)body[0]=prefix.Value;
    BinaryPrimitives.WriteInt32LittleEndian(body.AsSpan(offset),values.Length);
    values.CopyTo(body,offset+4);
    return body;
}
void Case(string name,ushort op,int? role,byte[] body){
    var updated=prior.WithInput(op,role,body);
    cases.Add(new{Name=name,Opcode=op,Role=role,Body=body,Before=prior,After=updated,
        Changed=!ReferenceEquals(prior,updated),AccountMessage=updated.AccountMessage(),
        OrdinaryValues=updated.Character(7).CharacterMessage(),OrdinaryBindings=updated.Character(7).BindingMessage(0),
        CreatorValues=updated.Character(8).CharacterMessage(),CreatorBindings=updated.Character(8).BindingMessage(10)});
    prior=updated;
}
var main=new byte[NativeGameOptions.MainSize];main[6]=3;main[82]=2;
Case("main-first",197,null,Counted(main));Case("main-repeat",197,7,Counted(main));
main=(byte[])main.Clone();main[82]=3;Case("main-texture-out-of-range",197,null,Counted(main));
main[82]=2;main[6]=4;Case("main-effects-out-of-range",197,null,Counted(main));
Case("flag-set",1932,null,[1,1]);Case("flag-repeat",1932,null,[1,1]);Case("flag-clear",1932,7,[1,0]);
Case("flag-invalid",1932,null,[2,1]);Case("flag-invalid-length",1932,null,[1]);
var page=Enumerable.Repeat((byte)99,300).ToArray();for(int i=0;i<page.Length;i+=60){page[i]=65;page[i+1]=0;}
Case("phrase-first",368,null,Counted(page,0));Case("phrase-repeat",368,null,Counted(page,0));
Case("phrase-second",368,null,Counted(page,1));page[1]=99;Case("phrase-unterminated",368,null,Counted(page,1));
Case("phrase-invalid-page",368,null,Counted(page,2));
var values=Enumerable.Repeat((byte)8,512).ToArray();
Case("values-no-role",439,null,Counted(values));Case("values-ordinary",439,7,Counted(values));
Case("values-repeat",439,7,Counted(values));Case("values-creator",439,8,Counted(values));
Case("values-invalid",439,7,Counted(new byte[511]));
byte[] bindings="action\t+003\r\nmove\t-99999999999\n"u8.ToArray();
Case("bindings-no-role",198,null,Counted(bindings));Case("bindings-ordinary",198,7,Counted(bindings));
Case("bindings-repeat",198,7,Counted(bindings));Case("bindings-creator",198,8,Counted("create\t1\n"u8.ToArray()));
Case("bindings-no-terminator",198,7,Counted("action\t1"u8.ToArray()));
Case("bindings-extra-tab",198,7,Counted("action\t1\t2\n"u8.ToArray()));
Case("bindings-invalid-count",198,7,[0,0,0,0,65]);
Case("bindings-empty",198,7,Counted([]));
Case("bindings-nul",198,7,Counted([65,9,49,0,10]));
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Cases=cases}));
Console.WriteLine($"CSHARP_NATIVE_SETTINGS_PASS cases={cases.Count}");
