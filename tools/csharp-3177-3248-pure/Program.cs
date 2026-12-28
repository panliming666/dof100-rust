// Single fixed-source build; each original independent read-only suite
// is executed unchanged within its own method. No DB, live session or network.
Rules3177.Run(args);
Rules3186.Run(args);
Rules3197.Run(args);
Rules3209.Run(args);
Rules3219.Run(args);
Rules3227.Run(args);
Rules3237.Run(args);
Console.WriteLine("CSHARP_3177_3248_SUITE_PASS groups=7 no-state=true no-db=true");
