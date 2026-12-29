// State: puts the original game at any point of its story, and says what state
// it is in.  No save game is read or written: Driver.cs' `newgame` starts a new
// game, and these set its state in memory:
//
//   party CID[:LEVEL] ...  who is in the party (character_status ids)
//   strong                the party at 9999 HP
//   gil N   item CONTENT N
//   goto MAP POINT        the game's own map change, to an entry point
//   gotocell MAP X Y [DIR]  the same, to a cell of the map
//   battle PARTY [BG]     fight monster_party PARTY here (BG battle_background_asset, 0 the map's)
//   bird PATH             the view from the air: camera, bent ground, flyers
//   get CAT N             read a story flag or variable
//   presets PATH          write the ScreenEffect command's presets as JSON
//   flags PATH            write every set flag and variable to PATH as JSON
//
// While the driver is armed nothing leaves the game: disk writes, cloud writes
// and Steam achievements are all refused, so a jump to the ending costs the
// owner nothing.
using System;
using System.IO;
using System.Linq;
using System.Text;
using HarmonyLib;
using Il2CppInterop.Runtime.InteropTypes.Arrays;
using Last.Management;
using UnityEngine;
using FileOps = Il2CppSystems.Files.FileOperationUtility;
using Storage = Last.Interpreter.DataStorage;

namespace AnimLogger
{
    internal static class State
    {
        static int _refused;

        internal static bool Guarded;     // every guard below is in place

        internal static void Init(Harmony h)
        {
            int n = 0;
            n += Guard(h, typeof(FileOps), "FileWrite", nameof(FileWritePre));
            n += Guard(h, typeof(FileOps), "FileDelete", nameof(FileDeletePre));
            foreach (var m in new[] { "SetAchievment", "SetAchievmentProgress", "UploadUserStats", "ResetProgress" })
                n += Guard(h, typeof(SteamSDKManager), m, nameof(Refuse));
            foreach (var m in new[] { "CloudFileWriteAsync", "CloudFileForget" })
                n += Guard(h, typeof(SteamSDKManager), m, nameof(Refuse));
            Guarded = n == 8;
            if (!Guarded) Plugin.L.LogError("State: only " + n + " of 8 guards are in place; state commands are off");
        }

        static int Guard(Harmony h, Type t, string name, string pre)
        {
            int n = 0;
            foreach (var m in t.GetMethods())
            {
                if (m.Name != name || m.DeclaringType != t) continue;
                try { h.Patch(m, prefix: new HarmonyMethod(typeof(State).GetMethod(pre, AccessTools.all))); n++; }
                catch (Exception e) { Plugin.L.LogWarning("State: could not guard " + t.Name + "." + name + ": " + e.Message); }
            }
            return n > 0 ? 1 : 0;
        }

        static bool FileWritePre(string __0, Il2CppStructArray<byte> __3, ref FileOps.ResultCode __result)
        {
            if (!Driver.Armed) return true;
            _refused++;
            __result = FileOps.ResultCode.Success;
            return false;
        }
        static bool FileDeletePre(ref FileOps.ResultCode __result)
        {
            if (!Driver.Armed) return true;
            _refused++;
            __result = FileOps.ResultCode.Success;
            return false;
        }
        static bool Refuse() { if (!Driver.Armed) return true; _refused++; return false; }

        // ---- the commands ---------------------------------------------------------
        internal static string Run(string cmd, string[] w, Func<int, string> rest)
        {
            if (!Guarded) return cmd + ": off, because the save and achievement guards could not be put in place";
            int num(int i, int d) => i < w.Length && int.TryParse(w[i], out var v) ? v : d;
            switch (cmd)
            {
                case "startat": return StartAt(num(1, 1), num(2, 1));
                case "party": return Party(w);
                case "slot": return SetSlot(w);
                case "op": return Op();
                case "syscall": return SysCall(w.Length > 1 ? w[1] : "");
                case "static": return Static(w.Length > 1 ? w[1] : "");
                case "owned": return Everyone();
                case "foehp": return FoeHp(num(1, 1));
                case "gauges": Watching = num(1, 1) != 0; return Gauges();
                case "endbattle": return EndBattle();
                case "still": return Still(num(1, 1) != 0);
                case "act": return ActNow(num(1, 1), w.Length > 2 ? w[2] : "h1", w.Length > 3 ? w[3] : "f1");
                case "foes": return Foes(num(1, 0), w);
                case "row": return Row(num(1, 0), w[^1] == "back");
                case "colosseum": return Colosseum(rest(1));
                case "bird": return Bird(rest(1));
                case "birdlog": return BirdLog(rest(1));
                case "strong": return Strong();
                // FFVI: Terra has learnt Trance (character 1, command 8; `Current.AddComamndTrance`)
                case "trance":
                    new OwnedCharacterClient().AddCommand(1, 8);
                    foreach (var c in UserDataManager.Instance().OwnedCharacterList) if (c != null && c.Id == 1) c.MagicLearningValue = 200;
                    return "trance";
                case "wound": return Wound(num(1, 0), num(2, 1), num(3, 0), num(4, 0));
                case "gil": return Gil(num(1, 0));
                case "look": return Look(num(1, 50), num(2, 0));
                // se ID [PLACE -50..50]: one sound; echoes N: the reverb of a map kind (0 off, 1 cave, 2 indoors, 3-5)
                case "se": return "se " + Il2CppSystem.SingletonMonoBehaviour<Last.Management.AudioManager>.Instance.PlaySe(num(1, 2), 0f, 0f, num(2, 0) / 100f);
                // tune ID: a tune (it must be loaded: the place's own, or one asked for twice)
                case "tune":
                {
                    var am = Il2CppSystem.SingletonMonoBehaviour<Last.Management.AudioManager>.Instance;
                    am.RequestLoadBGMAsset(num(1, 0));
                    return "tune " + am.PlayBgm(num(1, 0), Last.Management.BgmChannel.Primary, 0f, num(2, 0), 0f, false);
                }
                // quiet: ends the tunes and the place's sounds
                case "quiet":
                {
                    var am = Il2CppSystem.SingletonMonoBehaviour<Last.Management.AudioManager>.Instance;
                    foreach (var c in new[] { 0, 1 }) { am.Stop((Last.Management.BgmChannel)c, 0f, false); am.Stop((Last.Management.EnvSeChannel)c, 0f); }
                    return "quiet";
                }
                case "echoes": return "echoes " + Il2CppSystem.SingletonMonoBehaviour<Last.Management.AudioManager>.Instance.SetReverbEffect(num(1, 0));
                case "item": return Item(num(1, 0), num(2, 1));
                case "command": return Command(num(1, 0), num(2, 0), num(3, 0));
                case "learn": return Learn(num(1, 0), num(2, 0));
                case "equip": return Equip(num(1, 0), num(2, 1), num(3, 0));
                // (goto MAP POINT SCRIPT: the scene comes with the map, as a script's
                // ChangeMap brings it; only then does its camera move)
                case "goto": return Goto(num(1, 0), num(2, 1), null, 0, w.Length > 3 ? w[3] : null);
                // gotocell MAP X Y [DIR] [Z]: cells count from the corner of
                // the map's own range (as `where` tells them); Z is the depth,
                // 249 = on the ground layer, 149 = on the upper one. Without
                // it the party would stand on no layer and meet no walls.
                case "gotocell": return Goto(num(1, 0), 0, new Vector3(num(2, 0), num(3, 0), num(5, 249)), num(4, 0));
                // In memory only: nothing is saved while the driver plays.
                case "encounters": UserDataManager.Instance().CheatSettingsData.IsEnableEncount = num(1, 1) != 0; return "encounters " + num(1, 1);
                case "vehicle": return Vehicle(num(1, 4), num(2, 1), num(3, 0), num(4, 0));
                case "battle": return Battle(num(1, 0), num(2, 0));
                case "get": return "get " + rest(1) + " = " + Get(w);
                case "flags": return Flags(rest(1));
                case "presets": return Presets(rest(1));
                case "guards": return "guards on; " + _refused + " writes refused so far";
            }
            return "unknown";
        }

        // The ScreenEffect command's presets (its first number picks one), with
        // every setting and timed change, as the game's code builds them.
        static string Presets(string path)
        {
            var all = Last.Map.ScreenEffectPresetData.Instance.GetScreenEffectPresetData();
            var b = new StringBuilder("[");
            for (int i = 0; i < all.Length; i++)
            {
                var p = all[i];
                b.Append(i > 0 ? ",\n{" : "\n{").Append("\"id\":").Append(i);
                if (p != null)
                {
                    foreach (var f in typeof(Last.Map.Filter.ScreenEffectSetting).GetProperties().Where(x => x.Name.Contains('_') && !x.Name.Contains("k__")))
                        b.Append(",\"").Append(f.Name).Append("\":\"").Append(Convert.ToString(f.GetValue(p.Setting), System.Globalization.CultureInfo.InvariantCulture)).Append('"');
                    foreach (var f in typeof(Last.Map.ScreenEffectPreset).GetProperties().Where(x => x.Name.IndexOf("task", StringComparison.OrdinalIgnoreCase) >= 0 && !x.Name.Contains("k__")))
                        if (f.GetValue(p) is Il2CppReferenceArray<Last.Map.ScreenEffectTask> ts)
                            foreach (var t in ts)
                                b.Append(",\"task ").Append(t.Name).Append("\":[").Append(t.Min.ToString(System.Globalization.CultureInfo.InvariantCulture)).Append(',').Append(t.Max.ToString(System.Globalization.CultureInfo.InvariantCulture)).Append(']');
                }
                b.Append('}');
            }
            File.WriteAllText(path, b.Append("\n]\n").ToString());
            return "presets: " + all.Length;
        }

        // Where the next new game begins: the game's own table says which map and
        // which opening scene.  In memory it now says the map asked for, and that
        // map's own set-up script in place of the opening.
        static string StartAt(int map, int point)
        {
            var mm = Last.Data.Master.MasterManager.Instance;
            var m = mm.GetData<Last.Data.Master.Map>(map);
            if (m == null) return "newgame: no map " + map;
            var list = mm.GetList<Last.Data.Master.InitializeData>();
            int n = 0;
            var ids = new System.Collections.Generic.List<(int, string, int, int)>();
            foreach (var e in list)
            {
                if (e.Value.KeyName == "INT_START_MAP_ID") ids.Add((e.Key, e.Value.KeyName, map, m.ScriptId));
                if (e.Value.KeyName == "INT_MAP_POINTIN") ids.Add((e.Key, e.Value.KeyName, point, 0));
            }
            foreach (var (id, key, a, b) in ids) { list[id] = new Last.Data.Master.InitializeData(id + "," + key + "," + a + "," + b); n++; }
            return n == 2 ? "new game starts at map " + map + " point " + point : "newgame: only " + n + " of 2 settings found";
        }

        // Who is in the party: `party 2:7 1:5` is Locke at level 7 and Terra at 5
        // (character_status ids). Whoever isn't owned yet joins as in the story;
        // levels are gained through the game's own growth, one at a time.
        // FFVI's Colosseum: for each thing that can be bet, who fights for it
        // and what is won. Named by reflection, as the other games lack it.
        static string Colosseum(string path)
        {
            var t = typeof(UserDataManager).Assembly.GetType("Serial.FF6.Management.ColosseumInfomationData");
            if (t == null) return "colosseum: not in this game";
            var d = Activator.CreateInstance(t);
            var foe = t.GetMethod("GetMonsterId"); var prize = t.GetMethod("GetRewardItemId"); var secret = t.GetMethod("IsRewardNameUnknown");
            var sb = new StringBuilder();
            int n = 0;
            for (int id = 1; id < 1200; id++)
            {
                if (Last.Data.Master.MasterManager.Instance.GetData<Last.Data.Master.Content>(id) == null) continue;
                try
                {
                    var a = new object[] { id };
                    sb.Append(id + " " + foe.Invoke(d, a) + " " + prize.Invoke(d, a) + " " + secret.Invoke(d, a) + "\n");
                    n++;
                }
                catch (Exception e) { sb.Append(id + " " + (e.InnerException ?? e).GetType().Name + "\n"); }
            }
            System.IO.File.WriteAllText(path, sb.ToString());
            return "colosseum: " + n + " things in " + path;
        }

        // The view from the air as numbers: its constants, camera, the strips of
        // the bent ground (corners in the camera's space) and whoever flies.
        static string Bird(string path)
        {
            var inv = System.Globalization.CultureInfo.InvariantCulture;
            var sb = new StringBuilder();
            Func<Vector3, string> v3 = v => string.Format(inv, "{0:0.####} {1:0.####} {2:0.####}", v.x, v.y, v.z);
            var asm = typeof(UserDataManager).Assembly;
            foreach (var name in new[] { "Last.Map.BirdViewController", "Last.Map.FieldPlayerAirshipConstants" })
            {
                var t = asm.GetType(name);
                if (t == null) continue;
                foreach (var p in t.GetProperties(System.Reflection.BindingFlags.Static | System.Reflection.BindingFlags.Public))
                    if (p.PropertyType == typeof(float)) try { sb.Append("const " + p.Name + " " + ((float)p.GetValue(null)).ToString(inv) + "\n"); } catch { }
            }
            var cam = GameObject.Find("Cameras/BirdView/CameraParent/CameraBirdView");
            if (cam == null) return "bird: no view from the air here";
            var c = cam.GetComponent<Camera>();
            var ct = cam.transform;
            sb.Append("camera " + v3(ct.position) + " angles " + v3(ct.eulerAngles) + " fov " + c.fieldOfView.ToString(inv) + " aspect " + c.aspect.ToString(inv) + "\n");
            var rt = GameObject.Find("Cameras/CameraBirdViewRT");
            if (rt != null) sb.Append("flat " + v3(rt.transform.position) + " angles " + v3(rt.transform.eulerAngles) + " half " + rt.GetComponent<Camera>().orthographicSize.ToString(inv) + "\n");
            var root = GameObject.Find("Cameras/BirdView");
            foreach (var f in root.GetComponentsInChildren<MeshFilter>(true))
            {
                var m = f.sharedMesh; if (m == null) continue;
                var vs = m.vertices; var uv = m.uv;
                sb.Append((f.gameObject.activeInHierarchy ? "mesh " : "off ") + f.name + " angles " + v3(f.transform.eulerAngles) + " scale " + v3(f.transform.lossyScale));
                var mr = f.GetComponent<MeshRenderer>();
                if (mr != null && mr.sharedMaterial != null) foreach (var n in mr.sharedMaterial.GetTexturePropertyNames())
                {
                    var tx = mr.sharedMaterial.GetTexture(n); var o = mr.sharedMaterial.GetTextureOffset(n); var z = mr.sharedMaterial.GetTextureScale(n);
                    if (tx != null) sb.Append(string.Format(inv, " [{0} {1} off {2:0.####} {3:0.####} scale {4:0.####} {5:0.####}]", n, tx.name, o.x, o.y, z.x, z.y));
                }
                for (int k = 0; k < vs.Length && k < 4; k++) sb.Append(" | " + v3(f.transform.TransformPoint(vs[k])) + " uv " + string.Format(inv, "{0:0.####} {1:0.####}", uv[k].x, uv[k].y));
                sb.Append('\n');
            }
            foreach (var r in UnityEngine.Object.FindObjectsOfType<SpriteRenderer>())
            {
                var p = r.transform; var full = p.name;
                while (p.parent != null) { p = p.parent; full = p.name + "/" + full; }
                if (!r.enabled || (r.gameObject.layer != 22 && !full.Contains("BirdView") && Math.Abs(r.transform.position.x - 5000) > 900)) continue;
                sb.Append("sprite " + full + " " + (r.sprite == null ? "-" : r.sprite.name) + " at " + v3(r.transform.position) + " angles " + v3(r.transform.eulerAngles) + " scale " + v3(r.transform.lossyScale) + " size " + (r.sprite == null ? "" : v3(r.sprite.bounds.size)) + "\n");
            }
            File.WriteAllText(path, sb.ToString());
            return "bird: " + path;
        }

        // `birdlog PATH`: every frame's heading, height and place, until `birdlog`.
        static StreamWriter _birdLog;
        static float _birdFrom;
        internal static string BirdLog(string path)
        {
            _birdLog?.Dispose(); _birdLog = null;
            if (path == "") return "birdlog off";
            _birdLog = new StreamWriter(path); _birdFrom = Time.time;
            _birdLog.WriteLine("time heading half camy campitch camroll fov shipy shipz x y cellx celly op ridex ridey lookx looky");
            return "birdlog: " + path;
        }
        internal static void BirdFrame(Transform p)
        {
            if (_birdLog == null) return;
            if (Instead != "" && RideInstead(Instead)) Instead = "";
            var inv = System.Globalization.CultureInfo.InvariantCulture;
            var cam = GameObject.Find("Cameras/BirdView/CameraParent/CameraBirdView");
            var rt = GameObject.Find("Cameras/CameraBirdViewRT");
            if (cam == null || rt == null) return;
            var ship = GameObject.Find("RootObject/FieldPlayer(Clone)/VisualParent/SerialOffset/Offset/BirdOffset/VisualInstanceBody");
            var fm = UnityEngine.Object.FindObjectOfType<FieldMap>();
            var s = ship == null ? Vector3.zero : ship.transform.position;
            var at = p == null ? Vector3.zero : p.position;
            // Where the camera looks, when nobody of the party is about.
            var follow = UnityEngine.Object.FindObjectOfType<CameraFollowing>();
            if ((p == null || at == Vector3.zero) && follow != null) at = follow.targetPosition;
            var cell = p == null || fm == null || fm.fieldController == null ? Vector3.zero : fm.fieldController.ConvertWorldPositionToCellPosition(at);
            // A ride (Serpent Trench, mine cart) moves a figure of its own.
            var ride = RideAt();
            var e = cam.transform.eulerAngles;
            var o = Op(); int k = o.IndexOf(" at "); o = k < 0 ? "-" : o.Substring(4).Replace(' ', '_');
            _birdLog.WriteLine(string.Format(inv, "{0:0.###} {1:0.##} {2:0.#} {3:0.##} {4:0.##} {5:0.##} {6:0.##} {7:0.##} {8:0.##} {9:0.###} {10:0.###} {11:0.##} {12:0.##} {13} {14:0.###} {15:0.###} {16:0.#} {17:0.#}",
                Time.time - _birdFrom, rt.transform.eulerAngles.z, rt.GetComponent<Camera>().orthographicSize, cam.transform.position.y, e.x, e.z, cam.GetComponent<Camera>().fieldOfView, s.y, s.z, at.x, at.y, cell.x, cell.y, o, ride.x, ride.y, rt.transform.position.x, rt.transform.position.y));
            _birdLog.Flush();
        }

        // The figure FFVI's `BirdViewSmoothTrail` moves, by way of the static that holds the ride.
        static System.Reflection.PropertyInfo _rider;
        static readonly System.Collections.Generic.List<System.Reflection.PropertyInfo> _rides = new();
        static bool _rideSought;
        static Vector3 RideAt()
        {
            if (!_rideSought)
            {
                _rideSought = true;
                foreach (var asm in AppDomain.CurrentDomain.GetAssemblies())
                foreach (var c in asm.GetName().Name == "Assembly-CSharp" ? asm.GetTypes() : new Type[0])
                {
                    if (c.Name != "Current" || !(c.FullName ?? "").Contains("SystemCall")) continue;
                    foreach (var t in c.GetProperties(System.Reflection.BindingFlags.Static | System.Reflection.BindingFlags.Public))
                        if (t.PropertyType.Name == "BirdViewSmoothTrail") _rides.Add(t);
                }
                if (_rides.Count > 0) foreach (var t in _rides[0].PropertyType.GetProperties())
                    if (typeof(Component).IsAssignableFrom(t.PropertyType)) _rider = t;
            }
            // Before a fork two rides run at once; the view follows the active one.
            var at = Vector3.zero;
            foreach (var r in _rides)
            {
                if (r.GetValue(null) is not { } v || _rider?.GetValue(v) is not Component who || who == null) continue;
                if (v.GetType().GetProperty("Active")?.GetValue(v) is true) return who.transform.position;
                if (at == Vector3.zero) at = who.transform.position;
            }
            return at;
        }

        // Scenes end where their fight would begin.
        internal static bool NoFight;
        internal static void EndBeforeFight()
        {
            if (!NoFight) return;
            var m = Last.Interpreter.Integrator.Instance?.mainCore?.mnemonics;
            if (m == null) return;
            int exit = -1;
            for (int k = 0; k < m.Length && exit < 0; k++) if (m[k]?.mnemonic == "Exit") exit = k;
            for (int k = 0; k < m.Length && exit >= 0; k++) if (m[k]?.mnemonic is "Encount" or "EncountBoss") m[k] = m[exit];
        }

        // Puts another ride's name into the running scene, before it gets there,
        // and has the scene end once the ride is over (no fight, no other map).
        internal static string Instead = "";
        static bool RideInstead(string name)
        {
            var c = Last.Interpreter.Integrator.Instance?.mainCore;
            if (c == null || c.mnemonics == null) return false;
            int at = -1, exit = -1;
            for (int k = 0; k < c.mnemonics.Length; k++)
            {
                var v = c.mnemonics[k]?.operands?.sValues;
                if (at < 0 && v != null && v.Length > 0 && v[0] != null && (v[0].StartsWith("蛇の道移動：") || v[0].StartsWith("トロッコ移動："))) at = k;
                if (at >= 0 && exit < 0 && c.mnemonics[k]?.mnemonic == "Exit") exit = k;
            }
            if (at < 0 || exit < 0) return false;
            var s = c.mnemonics[at].operands.sValues;
            s[0] = s[0].Substring(0, s[0].IndexOf('：') + 1) + name;
            for (int k = at + 1; k < exit; k++)
                if (c.mnemonics[k]?.mnemonic is "Encount" or "ChangeMap" or "FadeOut" or "Branch") c.mnemonics[k] = c.mnemonics[exit];
            return true;
        }

        // Has the script gone on from the command that rides?
        static bool _riding;
        internal static bool Ridden()
        {
            var op = Op();
            bool on = op.Contains("蛇の道移動") || op.Contains("トロッコ移動"), over = _riding && !on;
            _riding = on;
            return over;
        }

        // Which script the original is on, and at which command.
        static string Op()
        {
            var ig = Last.Interpreter.Integrator.Instance;
            if (ig == null) return "op: none";
            var c = ig.mainCore;
            var said = "op: " + ig.scriptName;
            if (c == null || c.currentInstruction == null) return said;
            var m = c.currentInstruction;
            int at = -1;
            for (int k = 0; c.mnemonics != null && k < c.mnemonics.Length; k++) if (c.mnemonics[k] != null && c.mnemonics[k].Pointer == m.Pointer) at = k;
            var o = m.operands;
            return said + " at " + at + " " + m.mnemonic + " " + (o?.sValues != null && o.sValues.Length > 0 ? o.sValues[0] : "") + " " + (o?.iValues != null && o.iValues.Length > 1 ? o.iValues[0] + "," + o.iValues[1] : "");
        }

        // FFVI's two and three parties: slot N CID[:LEVEL] ... fills party N (1 to 3).
        static int _slot = -1;
        static string SetSlot(string[] w)
        {
            if (w.Length < 3) return "slot: N CID[:LEVEL] ...";
            _slot = int.Parse(w[1]);
            try { return Party(w.Skip(1).ToArray()); }
            finally { _slot = -1; }
        }
        static string Slot(UserDataManager um, int n, System.Collections.Generic.List<int> ids)
        {
            var cl = new CorpsClient();
            for (int i = 0; i < 4; i++) cl.SetSlot((UserDataManager.CorpsSlot)(n - 1), i, i < ids.Count ? ids[i] : 0);
            return " in party " + n;
        }

        static string Party(string[] w)
        {
            var um = UserDataManager.Instance();
            if (um == null || w.Length < 2) return "party: CID[:LEVEL] ...";
            var cl = new OwnedCharacterClient();
            var ids = new System.Collections.Generic.List<int>();
            var said = new StringBuilder("party");
            foreach (var spec in w.Skip(1))
            {
                var p = spec.Split(':');
                int cid = int.Parse(p[0]), lv = p.Length > 1 ? int.Parse(p[1]) : 0;
                var c = Owned(um, cid);
                if (c == null)
                {
                    var m = Last.Data.Master.MasterManager.Instance.GetData<Last.Data.Master.CharacterStatus>(cid);
                    if (m == null) return "party: no character_status " + cid;
                    cl.AddFromMaster(m, "");
                    c = Owned(um, cid);
                    if (c == null) return "party: " + cid + " did not join";
                }
                if (lv > c.Parameter.BaseLevel)
                {
                    var up = StatusUpProviderInstanceManager.Instance().GetCurrentProvider();
                    for (int k = c.Parameter.BaseLevel + 1; k <= lv && up != null; k++)
                    {
                        int need = c.GetNextExp();
                        if (need <= 0) break;          // FFII has no levels
                        c.AdditionalExp += need;
                        var r = up.Execution(c, k);
                        if (r != null) { cl.SetOwnedCharacter(r); c = Owned(um, cid); }
                    }
                }
                cl.SetEnableCorps(c.Id, true);
                // As joining does: the lists of who can wear a thing go by it.
                new UserDataClient().AddReleaseJob(c.JobId);
                c.UpdateParameter();
                c.Parameter.currentHP = c.Parameter.ConfirmedMaxHp();
                c.Parameter.currentMP = c.Parameter.ConfirmedMaxMp();
                ids.Add(c.Id);
                said.Append(" " + cid + " " + c.Name + " lv" + c.Parameter.ConfirmedLevel() + " hp" + c.Parameter.currentHP + ",");
            }
            if (_slot >= 0) return said + Slot(um, _slot, ids);
            var corps = um.corpsList;
            for (int i = 0; i < corps.Count; i++) corps[i].CharacterId = i < ids.Count ? ids[i] : 0;
            if (corps.Count < ids.Count) said.Append(" only " + corps.Count + " places!");
            return said.ToString();
        }
        // One of the game's own script calls by its function's name (JoinMash),
        // with no script behind it: only those that need none will do.
        static string SysCall(string name)
        {
            foreach (var asm in AppDomain.CurrentDomain.GetAssemblies())
            {
                if (asm.GetName().Name != "Assembly-CSharp") continue;
                foreach (var t in asm.GetTypes())
                {
                    if (t.Name != "Current" || t.FullName == null || !t.FullName.Contains("SystemCall")) continue;
                    foreach (var m in t.GetMethods(System.Reflection.BindingFlags.Static | System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.NonPublic))
                    {
                        if (m.Name != name || m.GetParameters().Length != 1) continue;
                        try { return "syscall " + name + " = " + m.Invoke(null, new object[] { null }) + "; " + Everyone(); }
                        catch (Exception e) { return "syscall " + name + ": " + (e.InnerException ?? e).Message.Split('\n')[0]; }
                    }
                }
            }
            return "syscall: no " + name;
        }

        // A static list of the script calls' class (numbers or number pairs).
        static string Static(string name)
        {
            foreach (var asm in AppDomain.CurrentDomain.GetAssemblies())
            foreach (var c in asm.GetName().Name == "Assembly-CSharp" ? asm.GetTypes() : new Type[0])
            foreach (var t in c.Name == "Current" && (c.FullName ?? "").Contains("SystemCall") ? c.GetProperties(System.Reflection.BindingFlags.Static | System.Reflection.BindingFlags.Public) : new System.Reflection.PropertyInfo[0])
            {
                if (t.Name != name) continue;
                var v = t.GetValue(null);
                var said = new StringBuilder("static " + name + " =");
                if (v is Il2CppInterop.Runtime.InteropTypes.Arrays.Il2CppStructArray<int> a) foreach (var x in a) said.Append(" " + x);
                else if (v is Il2CppSystem.Collections.Generic.Dictionary<int, int> d) foreach (var x in d) said.Append(" " + x.Key + ":" + x.Value);
                else said.Append(" " + v);
                return said.ToString();
            }
            return "static: no " + name;
        }

        // The foes at N HP at most, to reach a boss's next stage.
        // Puts someone of the party in the front or the back row.
        static string Row(int cid, bool back)
        {
            var um = UserDataManager.Instance();
            var said = new StringBuilder("rows now");
            cid = Owned(um, cid)?.Id ?? cid;    // the rows go by this number
            for (int round = 0; round < 2; round++)
            {
                var l = um.GetCorpsListClone();
                for (int i = 0; i < l.Count; i++)
                {
                    if (round == 0 && l[i].CharacterId == cid)
                        new CorpsClient().SetId(i, back ? Last.Defaine.User.CorpsId.Back : Last.Defaine.User.CorpsId.Front);
                    if (round == 1) said.Append(" " + l[i].CharacterId + ":" + l[i].Id);
                }
            }
            return said.ToString();
        }

        // Who is in a formation from now on, in this run's memory only:
        // foes PARTY MONSTER X Y ... It opens without a surprise.
        static string Foes(int id, string[] w)
        {
            var p = Last.Data.Master.MasterManager.Instance.GetData<Last.Data.Master.MonsterParty>(id);
            if (p == null) return "foes: no monster_party " + id;
            var t = typeof(Last.Data.Master.MonsterParty);
            void Put(string name, int v) => t.GetProperty(name).SetValue(p, v);
            for (int k = 1; k <= 6; k++) Put("BattlePattern" + k, k == 1 ? 1 : 0);
            for (int k = 0; k < 9; k++)
            {
                int at(int j) => 2 + 3 * k + j < w.Length ? int.Parse(w[2 + 3 * k + j]) : 0;
                Put("Monster" + (k + 1), at(0));
                Put("Monster" + (k + 1) + "XPosition", at(1));
                Put("Monster" + (k + 1) + "YPosition", at(2));
                Put("Monster" + (k + 1) + "Group", 1);
            }
            return "foes of " + id + " changed";
        }

        // Ends the fight as if the party had fled (the engine's own test button).
        static string EndBattle()
        {
            var b = Last.Battle.BattlePlugManager.instance;
            if (b == null || !b.isBattle) return "endbattle: no fight";
            var j = b.BattleEndJugment;
            j.resultType = Last.Battle.BattleEndJugment.ResultType.Escape;
            j.Force();
            return "endbattle";
        }

        // The foes let their turns go by (as Laragorn does while away).
        static bool _still;
        static string Still(bool on)
        {
            _still = on;
            var b = Last.Battle.BattlePlugManager.instance;
            if (b == null || !b.isBattle) return "still: no fight";
            foreach (var u in b.GetEnemyUnits()) if (u != null) Hold(u, on);
            return "still " + on;
        }
        // The game counts these calls, so each foe is held once and freed once.
        static readonly System.Collections.Generic.HashSet<IntPtr> _held = new();
        static void Hold(Last.Battle.BattleUnitData u, bool on)
        {
            if (on ? _held.Add(u.Pointer) : _held.Remove(u.Pointer)) u.SetActNotPossible(on);
        }

        // act ABILITY WHO AT: someone in the fight does that move at once, as the
        // battle scripts have it done (`Current.InstanseActAbility`). h1 to h4
        // the heroes, f1 to f9 the foes in their order; `heroes`, `foes` a side.
        static string ActNow(int ability, string who, string at)
        {
            var b = Last.Battle.BattlePlugManager.instance;
            if (b == null || !b.isBattle) return "act: no fight";
            var ab = Last.Data.Master.MasterManager.Instance.GetData<Last.Data.Master.Ability>(ability);
            if (ab == null) return "act: no ability " + ability;
            var heroes = new System.Collections.Generic.List<Last.Battle.BattleUnitData>();
            var foes = new System.Collections.Generic.List<Last.Battle.BattleUnitData>();
            foreach (var u in b.GetPlayerUnits()) if (u != null) heroes.Add(u);
            foreach (var u in b.GetEnemyUnits()) if (u != null) foes.Add(u);
            System.Collections.Generic.List<Last.Battle.BattleUnitData> of(string s)
            {
                if (s == "heroes") return heroes;
                if (s == "foes") return foes;
                var side = s[0] == 'h' ? heroes : foes;
                return int.TryParse(s.Substring(1), out var k) && k >= 1 && k <= side.Count ? side.GetRange(k - 1, 1) : new();
            }
            // What the move before this one left, for counting many of a kind
            // (`left ABILITY WHO AT h1 HP/MAX MP/MAX [conditions] …`).
            string left = _told == null ? "" : "left " + _told + Left('h', heroes) + Left('f', foes, Loot(b)) + "\n";
            _told = ability + " " + who + " " + at;
            Refresh(b, heroes);
            Refresh(b, foes);
            var by = of(who);
            // (a foe held `still` can't be told to act either)
            if (_still) foreach (var u in foes) Hold(u, by.Count == 0 || u.Pointer != by[0].Pointer);
            _freed = _still && by.Count > 0 && who[0] == 'f' ? by[0] : null;
            var targets = of(at);
            if (by.Count == 0 || targets.Count == 0) return "act: nobody at " + who + " or " + at;
            var list = new Il2CppSystem.Collections.Generic.List<Last.Data.Master.Ability>();
            list.Add(ab);
            bool own = who[0] == at[0];
            var kind = at.Length > 2 ? (own ? "AllMember" : "AllEnemy") : who == at ? "Self" : own ? "SingleMember" : "SingleEnemy";
            // The games' constructors differ in their last arguments.
            foreach (var c in typeof(Last.Battle.BattleActData).GetConstructors())
            {
                var ps = c.GetParameters();
                if (ps.Length < 6 || ps[3].ParameterType != list.GetType() || !ps[4].ParameterType.IsEnum) continue;
                var args = new object[ps.Length];
                for (int i = 0; i < ps.Length; i++)
                {
                    var t = ps[i].ParameterType;
                    args[i] = i == 0 ? by[0] : i == 1 ? new Il2CppReferenceArray<Last.Battle.BattleUnitData>(targets.ToArray()) : i == 3 ? list
                        : i == 4 ? Enum.Parse(t, "Interrupt") : i == 5 ? Enum.Parse(t, kind) : t == typeof(int) ? 1 : t.IsValueType ? Activator.CreateInstance(t) : null;
                }
                b.BattleActExection.SetBattleActData((Last.Battle.BattleActData)c.Invoke(args));
                return left + "act " + ability + " by " + who + " at " + at;
            }
            return "act: this game has no such call";
        }

        static string _told;
        static Last.Battle.BattleUnitData _freed;
        // What was stolen since the last move, as conditions from 10000 on; the
        // foes have it again.
        static string Loot(Last.Battle.BattlePlugManager b)
        {
            var s = "";
            var plug = b.BattleStealItemPlug;
            if (plug?.stealItems == null) return s;
            foreach (var i in plug.stealItems) s += "," + (10000 + i.Key);
            plug.stealItems.Clear();
            plug.stealedTargetsDic?.Clear();
            return s;
        }

        static string Left(char side, System.Collections.Generic.List<Last.Battle.BattleUnitData> all, string more = "")
        {
            var s = new StringBuilder();
            for (int k = 0; k < all.Count; k++)
            {
                var p = all[k]?.BattleUnitDataInfo?.Parameter;
                if (p == null) continue;
                var ids = new System.Collections.Generic.List<string>();
                foreach (var c in p.CurrentConditionList) if (c != null) ids.Add(c.Id.ToString());
                s.Append($" {side}{k + 1} {p.currentHP}/{p.ConfirmedMaxHp()} {p.currentMP}/{p.ConfirmedMaxMp()} [{(string.Join(",", ids) + more).TrimStart(',')}]");
            }
            return s.ToString();
        }

        // Nobody acts and nobody waits to: `act` starts then.
        public static bool Calm()
        {
            var b = Last.Battle.BattlePlugManager.instance;
            if (b == null || !b.isBattle) return true;
            bool calm = b.BattleActExection.InStagingBattleActData == null && b.BattleActExection.IsEmptyActStack();
            // A foe freed for one move is held again once that has begun.
            if (!calm && _freed != null) { Hold(_freed, true); _freed = null; }
            return calm;
        }

        // Full HP and MP and no conditions, for both sides.
        static void Refresh(Last.Battle.BattlePlugManager b, System.Collections.Generic.List<Last.Battle.BattleUnitData> all)
        {
            foreach (var u in all)
            {
                var p = u?.BattleUnitDataInfo?.Parameter;
                if (p == null) continue;
                var ids = new System.Collections.Generic.List<int>();
                foreach (var c in p.CurrentConditionList) if (c != null) ids.Add(c.Id);
                foreach (var id in ids) try { b.BattleConditionController.InterruptRemoveCondition(u, id); } catch (Exception) { }
                p.currentHP = p.ConfirmedMaxHp();
                p.currentMP = p.ConfirmedMaxMp();
            }
        }

        // gauges [0/1]: every fifth of a second, how full each gauge is (heroes,
        // then foes), the monster scripts' clock (! while it stands still) and
        // which step of a move is being done.
        internal static bool Watching;
        internal static string Gauges()
        {
            var b = Last.Battle.BattlePlugManager.instance;
            if (b == null || !b.isBattle) return "gauges none";
            var said = new StringBuilder("gauges clock " + b.elapsedTime.ToString("0.00") + (b.elapsedTimeStop ? "!" : "") + " step " + b.BattleActExection?.nowState);
            var atb = b.BattleProgress?.TryCast<Last.Battle.BattleProgressATB>();
            if (atb == null) return said.ToString();
            void Add(Last.Battle.BattleUnitData u)
            {
                if (u != null && atb.gaugeStatusDictionary.TryGetValue(u, out var v)) said.Append(" " + v.ToString("0.0"));
            }
            foreach (var u in b.GetPlayerUnits()) Add(u);
            said.Append(" |");
            foreach (var u in b.GetEnemyUnits()) Add(u);
            return said.ToString();
        }
        static string FoeHp(int n)
        {
            var b = Last.Battle.BattlePlugManager.instance;
            if (b == null || !b.isBattle) return "foehp: no fight";
            var said = new StringBuilder("foehp");
            foreach (var u in b.GetEnemyUnits())
            {
                var p = u?.BattleUnitDataInfo?.Parameter;
                if (p == null) continue;
                said.Append(" " + p.currentHP);
                if (p.currentHP > n) p.currentHP = n;
            }
            return said.ToString();
        }

        // Everyone who ever joined, with level and most HP.
        // The abilities somebody has (master table `ability`), learnt or being learnt.
        static string Known(Last.Data.User.OwnedCharacterData c)
        {
            var said = new StringBuilder(" knows");
            var list = c.OwnedAbilityList;
            if (list != null)
                foreach (var a in list)
                    if (a != null && a.Ability != null) said.Append(" " + a.Ability.Id + (a.SkillLevel != 100 ? "(" + a.SkillLevel + ")" : ""));
            return said.ToString();
        }
        static string Everyone()
        {
            var um = UserDataManager.Instance();
            if (um == null) return "owned: none";
            var said = new StringBuilder("owned");
            foreach (var c in um.OwnedCharacterList)
                if (c != null) said.Append(" " + c.characterStatusId + ":" + c.Parameter.ConfirmedLevel() + " hp" + c.Parameter.ConfirmedMaxHp() + " exp" + c.CurrentExp + Known(c) + ",");
            return said.ToString();
        }
        static Last.Data.User.OwnedCharacterData Owned(UserDataManager um, int cid)
        {
            foreach (var c in um.OwnedCharacterList) if (c != null && c.characterStatusId == cid) return c;
            return null;
        }

        // The party made hard to fell, to watch a fight's scripts play out.
        static string Strong()
        {
            foreach (var c in UserDataManager.Instance().OwnedCharacterList)
            {
                if (c == null) continue;
                c.Parameter.BaseMaxHp = 9999;
                c.UpdateParameter();
                c.Parameter.currentHP = c.Parameter.ConfirmedMaxHp();
            }
            return "strong";
        }

        /// A member's HP and MP as they are now, and a condition they carry; no
        /// HP is a knock-out.
        static string Wound(int cid, int hp, int mp, int condition)
        {
            var c = Owned(UserDataManager.Instance(), cid);
            if (c == null) return "wound: no such member";
            c.Parameter.currentHP = hp;
            c.Parameter.currentMP = mp;
            if (hp == 0) new Last.Management.OwnedCharacterClient().AddCondition(c.Id, 5);
            if (condition > 0) new Last.Management.OwnedCharacterClient().AddCondition(c.Id, condition);
            return "wound " + cid + " " + hp + " " + mp;
        }

        /// The picture's brightness (50 is the usual) and the Classic display,
        /// on the picture alone: the settings keep what they say.
        static string Look(int brightness, int classic)
        {
            PostProcessLite.SetBrightness(brightness);
            PostProcessLite.SetFakeCRT(classic != 0);
            return "look " + brightness + " " + classic;
        }

        static string Gil(int n)
        {
            UserDataManager.Instance().OwendGil = n;
            return "gil " + n;
        }
        static string Item(int content, int n)
        {
            new OwnedItemClient().AddOwnedItem(content, n);
            return "item " + content + " +" + n;
        }

        // Someone's command becomes another, as a relic does on the equipment screen.
        static string Command(int cid, int from, int to)
        {
            var c = Owned(UserDataManager.Instance(), cid);
            var m = Last.Data.Master.MasterManager.Instance.GetData<Last.Data.Master.Command>(to);
            if (c == null || m == null) return "command: no such member or command";
            for (int i = 0; i < c.CommandList.Count; i++)
                if (c.CommandList[i] != null && c.CommandList[i].Id == from) { c.CommandList[i] = m; return "command " + cid + " " + from + " " + to; }
            return "command: " + cid + " has no " + from;
        }

        // Someone knows that ability from now on (as `StatusUpProvider.ExecutionLearning` does it).
        static string Learn(int cid, int ability)
        {
            var c = Owned(UserDataManager.Instance(), cid);
            var master = Last.Data.Master.MasterManager.Instance;
            var a = master.GetData<Last.Data.Master.Ability>(ability);
            if (c == null || a == null) return "learn: no such member or ability";
            Last.Data.Master.Content content = null;
            foreach (var kv in master.GetList<Last.Data.Master.Content>())
                if (kv.Value.TypeId == 4 && kv.Value.TypeValue == ability) content = kv.Value;
            var o = new Last.Data.User.OwnedAbility(a, content, 100);
            c.OwnedAbilityList.Add(o);
            if (c.AbilityDictionary != null)
                foreach (var kv in c.AbilityDictionary)
                    if (kv.Key != null && kv.Key.Id == a.TypeId) kv.Value.Add(o);
            return "learn " + cid + " " + ability + (content == null ? " (no content)" : "");
        }

        // Someone wears that content in that slot (1 and 2 the hands, 3 head,
        // 4 body, 5 and 6 relics), from now on.
        static string Equip(int cid, int slot, int content)
        {
            var c = Owned(UserDataManager.Instance(), cid);
            var m = Last.Data.Master.MasterManager.Instance.GetData<Last.Data.Master.Content>(content);
            if (c == null || m == null) return "equip: no " + (c == null ? "member " + cid : "content " + content);
            var o = new OwnedItemClient();
            o.AddOwnedItem(content, 1);
            c.SetEquip((Last.Defaine.EquipSlotType)slot, o.CreateOwnedItem(m, 1));
            c.UpdateParameter();
            return "equip " + cid + " " + slot + " " + content;
        }

        static Last.Map.FieldController Field(out FieldMap fm)
        {
            fm = UnityEngine.Object.FindObjectOfType<FieldMap>();
            return fm != null ? fm.fieldController : null;
        }

        static string Goto(int map, int point, Vector3? cell, int dir, string script = null)
        {
            var fc = Field(out _);
            if (fc == null || fc.eventHandle == null) return "goto: no field map (`newgame` first)";
            var d = new Last.Map.LoadData();
            if (cell.HasValue) d.NextMapData(map, cell.Value, 1, dir);
            else d.NextMapData(map, point);
            if (script != null) Last.Interpreter.Integrator.Instance.reservedScript = script;
            fc.eventHandle.EventGotoMap(d, false, false);
            return "goto map " + map + (cell.HasValue ? " cell " + cell.Value.x + "," + cell.Value.y : " point " + point);
        }

        // vehicle TYPE MAP X Y: leaves a vehicle there, as the scripts' SetVehicle
        // does (types: master/transportation.csv; cells as in the scripts).
        // What the key for getting off does.
        internal static string GetOff()
        {
            var fc = Field(out _);
            if (fc == null) return "getoff: no field map";
            var said = "getoff:";
            var all = System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.NonPublic;
            foreach (var m in typeof(Last.Map.FieldController).GetMethods(all))
                if (m.Name == "CanLand" && m.GetParameters().Length == 0) said += " can land " + m.Invoke(fc, null);
            foreach (var m in typeof(Last.Map.FieldController).GetMethods(all))
                if (m.Name == "BoardingTransportationAction" && m.GetParameters().Length == 0) return said + ", done " + m.Invoke(fc, null);
            return said + " this game has no such call";
        }

        static string Vehicle(int type, int map, int x, int y)
        {
            var fc = Field(out _);
            if (fc == null) return "vehicle: no field map";
            // The games differ in this call's types: found by name, each
            // argument made as this game wants it.
            foreach (var m in typeof(Last.Map.FieldController).GetMethods())
            {
                if (m.Name != "TransportationEnabled") continue;
                var ps = m.GetParameters();
                var args = new object[ps.Length];
                for (int i = 0; i < ps.Length; i++)
                {
                    var t = ps[i].ParameterType;
                    if (t == typeof(bool)) { args[i] = true; continue; }
                    if (t == typeof(int)) { args[i] = i == 0 ? type : map; continue; }
                    if (!t.IsGenericType) return "vehicle: unknown argument " + t;
                    var of = t.GetGenericArguments()[0];
                    object v = of == typeof(Vector2) ? new Vector2(x, y) : of == typeof(Vector3) ? new Vector3(x, y, 0) : of.IsEnum ? Enum.Parse(of, "GroundLayer") : (object)2;
                    args[i] = Activator.CreateInstance(t, v);
                }
                m.Invoke(fc, args);
                return "vehicle " + type + " on map " + map + " at " + x + "," + y;
            }
            return "vehicle: this game has no such call";
        }

        static string Battle(int id, int bg)
        {
            var fc = Field(out _);
            if (fc == null) return "battle: no field map";
            var party = Last.Data.Master.MasterManager.Instance.GetData<Last.Data.Master.MonsterParty>(id);
            if (party == null) return "battle: no monster_party " + id;
            fc.Last_Map_IMapEncounter_ExcuteEncount(party, bg);
            return "battle party " + id;
        }

        internal static bool InBattle()
        {
            try { var b = Last.Battle.BattlePlugManager.instance; return b != null && b.isBattle; } catch { return false; }
        }

        static string Get(string[] w)
        {
            var ds = Storage.instance;
            if (ds == null || w.Length < 3) return "no data storage";
            return Enum.TryParse<Storage.Category>("k" + w[1], out var cat) ? ds.Get(cat, int.Parse(w[2])).ToString() : "no category " + w[1];
        }

        static string Flags(string path)
        {
            var ds = Storage.instance;
            if (ds == null) return "flags: no data storage";
            File.WriteAllText(Driver.WinPath(path), ds.Serialize());
            return "flags written to " + path;
        }
    }
}
