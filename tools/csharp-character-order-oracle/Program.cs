using System.Buffers.Binary;
using System.Text.Json;
using FreshRoot;

if(args.Length!=1)throw new ArgumentException("explicit output path required");
var source=new List<CharRow>{new(1,"owner",0,"Role1",1,0,"{ \"raw\" : 1 }"){FavoriteSlot=2},new(2,"owner",3,"Role2",1,0,"{ \"raw\" : 2 }"),new(3,"owner",5,"Role3",1,0,"{ \"raw\" : 3 }"){FavoriteSlot=4}};
var cases=new List<object>();
byte[] Body(bool swap,bool before, bool sourceFixed,uint from,bool targetFixed,uint target){
    int offset=swap?1:2;var body=new byte[16];body[0]=(byte)(swap?1:0);if(!swap)body[1]=(byte)(before?1:0);
    body[offset]=(byte)(sourceFixed?1:0);BinaryPrimitives.WriteUInt32LittleEndian(body.AsSpan(offset+1),from);
    body[offset+5]=(byte)(targetFixed?1:0);BinaryPrimitives.WriteUInt32LittleEndian(body.AsSpan(offset+6),target);return body;
}
void Case(string name,byte[] body){
    var request=CharacterOrderRequest.Read(body);var result=request==null?null:CharacterOrder.Plan(source,request);
    cases.Add(new{Name=name,Body=body,Before=source,After=result,Accepted=result!=null});
}
Case("swap-list",Body(true,false,false,0,false,2));
Case("swap-self",Body(true,false,false,1,false,1));
Case("swap-favorite-list",Body(true,false,true,2,false,1));
Case("swap-list-favorite",Body(true,false,false,1,true,4));
Case("swap-favorites",Body(true,false,true,2,true,4));
Case("insert-before",Body(false,true,false,2,false,0));
Case("insert-after",Body(false,false,false,0,false,2));
Case("insert-before-self",Body(false,true,false,1,false,1));
Case("insert-from-favorite",Body(false,false,true,2,false,2));
Case("favorite-empty",Body(false,false,false,1,true,5));
Case("favorite-present",Body(false,true,false,1,true,4));
Case("favorite-old-to-empty",Body(false,false,true,2,true,5));
Case("source-favorite-empty",Body(false,false,true,3,false,1));
Case("target-favorite-out-of-range",Body(false,false,false,1,true,6));
Case("target-list-out-of-range",Body(false,false,false,1,false,3));
Case("trimmed-body",Body(false,true,false,2,false,0)[..6]);
Case("bad-padding",Body(true,false,false,0,false,2)[..15].Concat(new byte[]{1}).ToArray());
Case("bad-length",new byte[17]);
Case("empty",[]);
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Cases=cases}));
Console.WriteLine($"CSHARP_CHARACTER_ORDER_PASS cases={cases.Count}");
