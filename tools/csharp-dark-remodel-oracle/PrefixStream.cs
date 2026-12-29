internal sealed class DarkPrefixStream(int failAt):Stream
{
 internal readonly MemoryStream Captured=new();private int frames;
 public override bool CanRead=>false;public override bool CanSeek=>false;public override bool CanWrite=>true;
 public override long Length=>Captured.Length;public override long Position{get=>Captured.Position;set=>throw new NotSupportedException();}
 private void Check(){if(frames++==failAt)throw new IOException("Synthetic source publication interruption");}
 public override void Write(byte[] buffer,int offset,int count){Check();Captured.Write(buffer,offset,count);}
 public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken cancellationToken=default){Check();return Captured.WriteAsync(buffer,cancellationToken);}
 public override Task WriteAsync(byte[] buffer,int offset,int count,CancellationToken cancellationToken){Check();return Captured.WriteAsync(buffer,offset,count,cancellationToken);}
 public override void Flush()=>Captured.Flush();public override Task FlushAsync(CancellationToken cancellationToken)=>Captured.FlushAsync(cancellationToken);
 public override int Read(byte[] buffer,int offset,int count)=>throw new NotSupportedException();public override long Seek(long offset,SeekOrigin origin)=>throw new NotSupportedException();public override void SetLength(long value)=>Captured.SetLength(value);
 protected override void Dispose(bool disposing){if(disposing)Captured.Dispose();base.Dispose(disposing);}
}
