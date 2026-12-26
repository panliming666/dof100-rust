using System;
using System.Buffers.Binary;
using System.IO;
using System.Text;
using FreshRoot;

if (args.Length != 1) throw new ArgumentException("Output vector path required");
using var output = new StreamWriter(args[0], false, new UTF8Encoding(false));
byte[][] bodies = [[], [0], [0,1,2,3,128,255], Encoding.ASCII.GetBytes("source-dev")];
void Row(string direction, byte cls, ushort op, ushort sequence, bool compressed, byte[] body, byte[] raw) =>
    output.WriteLine($"{direction}\t{cls}\t{op}\t{sequence}\t{(compressed?1:0)}\t{Convert.ToHexString(body)}\t{Convert.ToHexString(raw)}");
for (int i=0;i<bodies.Length;i++) {
    var body=bodies[i];
    ushort sequence=(ushort)(65535-i);
    Row("S2C",1,1,sequence,false,body,Wire.EncodeServer(1,1,sequence,body));
    Row("S2C",0,1,sequence,false,body,Wire.EncodeServer(0,1,sequence,body));
    Row("S2C",0,342,sequence,true,body,Wire.EncodeServer(0,342,sequence,body,true));
    byte cls=(byte)(i%2);
    byte[] raw=new byte[13+body.Length];
    raw[0]=cls;
    BinaryPrimitives.WriteUInt16LittleEndian(raw.AsSpan(1),1);
    BinaryPrimitives.WriteInt32LittleEndian(raw.AsSpan(3),raw.Length);
    BinaryPrimitives.WriteUInt16LittleEndian(raw.AsSpan(11),sequence);
    body.CopyTo(raw,13);
    if(cls==0)Wire.ObfuscateChannelInfo(raw.AsSpan(13));
    BinaryPrimitives.WriteUInt32LittleEndian(raw.AsSpan(7),Wire.Checksum(raw.AsSpan(11)));
    var decoded=Wire.DecodeClient(raw);
    Row("C2S",decoded.Cls,decoded.Op,decoded.Seq,false,decoded.Body,raw);
}
