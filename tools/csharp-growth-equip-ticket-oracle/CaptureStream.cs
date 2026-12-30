internal sealed class GrowthTicketCaptureStream:Stream
{
 internal readonly MemoryStream Captured=new();internal Action<ReadOnlyMemory<byte>>? BeforeSend;internal int? FailAt;private int count;
 internal void Reset(){Captured.SetLength(0);Captured.Position=0;count=0;BeforeSend=null;FailAt=null;}
 private void WriteCore(ReadOnlyMemory<byte> bytes){BeforeSend?.Invoke(bytes);if(count++==FailAt)throw new IOException("Synthetic equipment ticket send interruption");Captured.Write(bytes.Span);}
 public override ValueTask WriteAsync(ReadOnlyMemory<byte> bytes,CancellationToken token=default){WriteCore(bytes);return ValueTask.CompletedTask;}
 public override Task WriteAsync(byte[] bytes,int offset,int length,CancellationToken token){WriteCore(bytes.AsMemory(offset,length));return Task.CompletedTask;}
 public override void Write(byte[] bytes,int offset,int length)=>WriteCore(bytes.AsMemory(offset,length));
 public override bool CanRead=>false;public override bool CanSeek=>false;public override bool CanWrite=>true;
 public override long Length=>Captured.Length;public override long Position{get=>Captured.Position;set=>throw new NotSupportedException();}
 public override void Flush(){}public override Task FlushAsync(CancellationToken token)=>Task.CompletedTask;
 public override int Read(byte[] bytes,int offset,int count)=>throw new NotSupportedException();public override long Seek(long offset,SeekOrigin origin)=>throw new NotSupportedException();public override void SetLength(long value)=>throw new NotSupportedException();
 protected override void Dispose(bool disposing){if(disposing)Captured.Dispose();base.Dispose(disposing);}
}
