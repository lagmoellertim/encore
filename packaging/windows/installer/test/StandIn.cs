// Stands in for encore.exe in the installer's test: writes down how it was started and stays open.
using System;
using System.IO;
using System.Threading;

static class StandIn
{
    static void Main(string[] args)
    {
        File.WriteAllText(Path.Combine(Path.GetTempPath(), "encore-started.txt"),
            AppDomain.CurrentDomain.BaseDirectory + "\n" + string.Join("|", args));
        Thread.Sleep(TimeSpan.FromMinutes(5));
    }
}
