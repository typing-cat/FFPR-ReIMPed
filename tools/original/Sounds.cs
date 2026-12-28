// What the game asks its audio manager for, written into the log as it asks:
//   {"k":"snd","t":seconds since the log began,"do":"PlaySe","a":["2","0",...]}
// Only calls that start, stop or change something.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Reflection;
using HarmonyLib;
using Last.Management;

namespace AnimLogger
{
    internal static class Sounds
    {
        static readonly HashSet<string> Kept = new HashSet<string> {
            "PlaySe", "PlayBgm", "PlayEnvSe", "PlayTitleBgm", "Stop", "StopSeByMasterId", "StopAllSuspendedSe",
            "Suspend", "SuspendAll", "SuspendAllSE", "Resume", "ResumeAll", "ResumeAllSE",
            "SetVolume", "SetVolumeSe", "SetReverbEffect", "Pitch", "Panning" };

        internal static void Init(Harmony h)
        {
            int n = 0;
            var pre = new HarmonyMethod(typeof(Sounds).GetMethod(nameof(Asked), AccessTools.all));
            foreach (var m in typeof(AudioManager).GetMethods(BindingFlags.Public | BindingFlags.Instance | BindingFlags.DeclaredOnly))
            {
                if (!Kept.Contains(m.Name) || m.IsGenericMethod) continue;
                try { h.Patch(m, prefix: pre); n++; }
                catch (Exception e) { Plugin.L.LogWarning("Sounds: could not hook " + m.Name + ": " + e.Message); }
            }
            Plugin.L.LogInfo("Sounds: " + n + " calls are logged");
        }

        static void Asked(MethodBase __originalMethod, object[] __args)
        {
            try
            {
                var s = new List<string>();
                foreach (var a in __args) s.Add(Convert.ToString(a, CultureInfo.InvariantCulture));
                // (the volumes are set before any log is on)
                if (__originalMethod.Name == "SetVolume") Plugin.L.LogInfo("SetVolume " + string.Join(" ", s));
                Core.I.Sound(__originalMethod.Name, s);
            }
            catch { }
        }
    }
}
