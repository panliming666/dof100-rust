// Shared test-only helpers extracted unchanged from the verified ordinary fixture.
using System;

internal static class OrdinaryWearFixture
{
    internal static byte[] Move(ushort first,uint item,ushort second,uint target,uint count=0){
        var b=new byte[28];BitConverter.GetBytes(first).CopyTo(b,1);BitConverter.GetBytes(item).CopyTo(b,3);
        BitConverter.GetBytes(count).CopyTo(b,7);BitConverter.GetBytes(second).CopyTo(b,12);BitConverter.GetBytes(target).CopyTo(b,14);return b;
    }

    internal static byte[] Wear(byte firstList,ushort first,uint item,byte secondList,ushort second,uint target,uint count=0){
        var b=Move(first,item,second,target,count);b[0]=firstList;b[11]=secondList;return b;
    }
}
