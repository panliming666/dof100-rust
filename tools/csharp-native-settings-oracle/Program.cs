using System.Buffers.Binary;
using System.Text.Json;
using FreshRoot;

// Exercise only the pinned source's real immutable settings planner and
// display methods. All inputs are synthetic account preferences; no live
// accounts, external services, or client authorization mechanisms are used.
if(args is ["--dispatch",var dispatchOutput]){await NativeSettingsDispatchOracle.Run(dispatchOutput);return;}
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
if(cases.Count!=28)throw new InvalidDataException("Original settings coverage changed");
var original=cases.ToArray();cases.Clear();
byte[] Tracked(params uint[] ids){var body=new List<byte>{checked((byte)ids.Length)};foreach(var id in ids)body.AddRange(BitConverter.GetBytes(id));return body.ToArray();}
Case("skip-no-role",1417,null,[1,0]);
Case("skip-empty",1417,7,[]);
Case("skip-short",1417,7,[1]);
Case("skip-long",1417,7,[1,0,0]);
Case("skip-sentinel",1417,7,[255,255]);
Case("skip-zero",1417,7,[0,0]);
Case("skip-repeat",1417,7,[0,0]);
Case("skip-upper",1417,7,[254,255]);
Case("skip-sibling",1417,8,[0,0]);
Case("tracked-no-role",498,null,Tracked(1));
Case("tracked-default-empty",498,7,Tracked());
Case("tracked-first",498,7,Tracked(3145,5936));
Case("tracked-repeat",498,7,Tracked(3145,5936));
Case("tracked-reorder",498,7,Tracked(5936,3145));
Case("tracked-duplicate",498,7,Tracked(1,1));
Case("tracked-zero",498,7,Tracked(0));
Case("tracked-sentinel",498,7,Tracked(uint.MaxValue));
Case("tracked-over-limit",498,7,Tracked(Enumerable.Range(1,33).Select(i=>(uint)i).ToArray()));
Case("tracked-short",498,7,[1,1,0,0]);
Case("tracked-long",498,7,[0,0]);
Case("tracked-limit",498,7,Tracked(Enumerable.Range(1,32).Select(i=>(uint)i).ToArray()));
Case("tracked-clear",498,7,Tracked());
Case("tracked-clear-repeat",498,7,Tracked());
Case("tracked-sibling",498,8,Tracked(4000000000));
Case("story-no-role",1438,null,BitConverter.GetBytes(50u));
Case("story-bad-length",1438,7,[50]);
Case("story-zero",1438,7,BitConverter.GetBytes(0u));
Case("story-first",1438,7,BitConverter.GetBytes(50u));
Case("story-repeat",1438,7,BitConverter.GetBytes(50u));
Case("story-limit",1438,7,BitConverter.GetBytes(100u));
Case("story-over-limit",1438,7,BitConverter.GetBytes(101u));
Case("story-lower",1438,7,BitConverter.GetBytes(99u));
var extended=cases.ToArray();cases.Clear();
prior=prior with {Characters=new(prior.Characters!){[7]=prior.Character(7) with {SkippedStories=Enumerable.Range(0,4095).Select(i=>(ushort)i).ToArray()}}};
Case("skip-last-space",1417,7,BitConverter.GetBytes((ushort)5000));
Case("skip-capacity",1417,7,BitConverter.GetBytes((ushort)5001));
var limits=cases.ToArray();
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit="c1a8d2be81b08db83ca07f8595bc9188253f1f09",Cases=original,ExtendedCases=extended,LimitCases=limits}));
Console.WriteLine($"CSHARP_NATIVE_SETTINGS_PASS cases={original.Length}");
Console.WriteLine($"CSHARP_NATIVE_SETTINGS_C1_PASS cases={extended.Length} limits={limits.Length}");
