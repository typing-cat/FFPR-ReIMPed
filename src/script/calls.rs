//! SysCalls: special requests of the scripts, by their original (Japanese) names.
use super::*;

impl Game {
    /// One of the scripts' own calls, made from elsewhere.
    pub fn call(&mut self, name: &str) {
        let _ = self.sys_call(name);
    }
    /// Special requests of the scripts, by their original (Japanese) names.
    /// Long because it is a list: one line for each request.
    pub(super) fn sys_call(&mut self, name: &str) -> Option<End> {
        if self.d.game == 5 {
            if let Some(e) = self.five_sys_call(name) {
                return e;
            }
        }
        if self.revive_call(name) || self.name_call(name) || self.join_call(name) || self.shop_call(name) || self.form_call(name) || self.switch_call(name) || self.ride_call(name) {
            return None;
        }
        match name {
            "MapEntryRoofControl" => self.f.show_roof = None,
            "タイマー一時停止" => self.s.timer_held = true,
            // "Change script on time-out" (no numbers): the countdown's own
            // script takes over once it reaches zero, which the field
            // already does each frame, in battle too.
            "時間切れでスクリプト変更" => {}
            "タイマー一時停止解除" => self.s.timer_held = false,
            "モノクロフィルターかける" => self.f.mono = true,
            "モノクロフィルターはずす" => self.f.mono = false,
            "荒れた海" => self.f.rough = true,
            "通常の海" => self.f.rough = false,
            "スカイボックススクロール：帝国へ" => self.capital_rises(),
            "スカイボックススクロール：OP" => self.opening_march(),
            "暗雲スカイボックス" | "通常スカイボックス" => self.change_sky(name),
            "砂嵐表示" => self.sandstorm(),
            "砂嵐非表示" => self.f.storm_to = 0.0,
            // FFVI slides layers of the map itself: the ghost train, the
            // clouds under the deck, the falls. Places, speeds and times
            // are the original's (Current.LayerScroll*, Scroll*, *PhantomTrain);
            // it holds the scene while a move lasts.
            n if n.starts_with("レイヤースクロール：") => self.slide_layers(&n["レイヤースクロール：".len()..]),
            "全レイヤーのスクロールリセット" => self.still_layers(),
            n if n.starts_with("背景変更：") => self.f.far_hidden = n.contains("黒") || n.ends_with("FO"),
            n if n.starts_with("瓦礫の塔頂上背景変更：") => self.f.far_hidden = n.contains("消去") || n.ends_with("フェードアウト"),
            "カメラターゲット変更：カメラ" => {
                let (cx, cy) = self.f.cam.unwrap_or_else(|| self.f.men.first().map_or((0.0, 0.0), |e| (e.x, e.y)));
                self.f.cam = Some((cx, cy));
            }
            "カメラターゲット変更：プレイヤー" => self.f.cam = None,
            "UI非表示" => self.f.no_ui = true,
            "ミニマップ表示" => self.f.no_ui = false,
            "セピア中めまい開始" | "セピア中めまい再生中" => self.f.dizzy = true,
            "セピア中めまい終了" => self.f.dizzy = false,
            "タイルカラー変更：白色" => {
                self.f.wash = (0xffffffff, 0.6);
                self.f.wash_to = (0.6, 0.0);
            }
            "タイルカラー変更：原色" => {
                self.f.wash = (0xffffffff, 0.0);
                self.f.wash_to = (0.0, 0.0);
            }
            n if n.starts_with("ED名前") => self.ending_name(n),
            n if n.starts_with("顔グラ表示") => self.ending_face(n),
            n if n.starts_with("スタッフロール再生：") => self.ending_roll(n),
            "スタッフロール終了待ち" => self.wait_for_roll(),
            n if n.starts_with("スタッフロール") || n == "ED上下マスクのみ終了" => {}
            n if n.starts_with("飛空艇目的地移動：") => self.fly_to(n),
            n if n.starts_with("トロッコ移動：") || n.starts_with("蛇の道移動：") => self.fly_on_rails(n),
            "トロッコ移動終了待" => {
                let left = self.f.cam_mv.as_ref().map_or(0.0, |m| m.left * m.secs);
                self.wait(left);
            }
            "シドタイマー：HPチェック" | "シドタイマー：一時停止" => self.cid_noted(name),
            "シドタイマー：タイマーチェック" | "シドタイマー：再開" => self.cid_looked_at(name),
            // Shadow's wait on the Floating Continent: the countdown itself
            // is the script's SetTimer; whether Shadow is waited for is told
            // by the flags the scripts set, so nothing more is kept here.
            "シャドウタイマー設定" | "シャドウタイマー解除" => {}
            // The opera: the performance itself. Its part is given in the
            // map's variable 7, which then tells whether it failed.
            "オペラアセット再生開始" => {
                let failed = self.opera(self.f.vars[7]);
                self.f.vars[7] = i32::from(failed);
            }
            n if n.starts_with("オペラ") => {}
            "全員の装備を外す" | "控えメンバーの装備を外す" => self.strip_gear(name),
            "最強装備" => self.best_gear(),
            "マップUI全て表示" => self.f.no_ui = false,
            // The ship waits in the air while the party is inside it.
            "バードビュー情報を保存" => {
                let at = self.f.men.first().map_or((self.s.at.x as f32, self.s.at.y as f32), |e| (e.x, e.y));
                self.s.hangs = Some((self.s.at.map, at.0, at.1, self.f.fly.heading, self.f.fly.alt));
            }
            "バードビュー情報を設定" => self.back_in_the_air(),
            // The words said last go by themselves while the party walks on
            // (FFVI's "hurry it up"): their <WAIT04>, by the fitted times.
            "一定時間後メッセージ消去" => self.f.msg_left = 0.45 + 0.24 * 4.0,
            // The cliff flashes with the ground, which the tile colour does.
            n if n.starts_with("ラストバトルの崖カラー変更") => {}
            "タイマー表示" => self.s.timer_hidden = false,
            n if n.contains("遠景") && (n.ends_with("のみ表示") || n.ends_with("遠景４スクロール")) => self.one_far_picture(n),
            "魔大陸遠景１フェードアウト" => self.f.far_hidden = true,
            // "Wait for a key or the tune's end": OK goes on at once.
            // The last save is offered; the scene then goes to it or to the title.
            "謎の幻獣戦バトルUI初期化" => {}
            "謎の幻獣戦バトルUI表示" => self.f.fight_windows = true,
            "謎の幻獣戦バトルUI非表示" => self.f.fight_windows = false,
            // Ours switches parties by itself (field/) and plays no demo
            // before the title.
            "RTS：マップスクリプト実行" | "現在マップのBGM再生" | "アドバタイズデモからタイトル遷移" => {}
            "AndYou表示" => self.f.ed_name = Some((crate::field::EdStep::AndYou, 0, 0.0)),
            "コンティニュー表示" => self.loading = self.offer_last_save().map(Box::new),
            "キー入力、BGM再生終了待ち" => self.wait_for_key_or_tune(),
            // Fixed routines with nothing to show in ours: the opera's and
            // the field's leader swaps and party placement, the back-row
            // placing of the last battle's line-up, the bestiary, the demo
            // flag, the airship landing's own show, the bird view's saved
            // settings, smoke following, the map manager and the ending's
            // stand-in copies of the heroes.
            "パペット入れ替え：解除" => self.end_cast(),
            n if n.starts_with("パペット入れ替え：") && self.d.game == 6 => self.swap_puppets(n),
            n if n.starts_with("パーティ配置：") && self.d.game == 6 => self.place_parties(&n["パーティ配置：".len()..]),
            n if n.starts_with("パペット入れ替え") || n.starts_with("パーティ配置") || n == "後列配置" => {}
            "後列配置：バナン" => self.banon_behind(),
            "最強装備：ティナ" | "最強装備：エドガー" => self.best_gear_for(name),
            // Cyan's dream teaches him every Bushido, Duncan Sabin's last Blitz.
            "アビリティ習得：必殺剣" => self.learn_all(3, 124..=131),
            "アビリティ習得：夢幻闘舞" => self.learn_all(6, 139..=139),
            // Terra may use Trance from here on: its command waits for state 56.
            "コマンド追加：トランス" => self.s.trance = true,
            "夢のダンジョン：分離" => self.dream_begins(),
            "夢のダンジョン：１人目合流" | "夢のダンジョン：２人目合流" => self.dream_joins(name),
            "コロシアム開始" => return self.coliseum_begins(),
            "コロシアム回復" => self.coliseum_heals(),
            // The Rename Card, used from the bag: whom, then the new name.
            "リネームカード" => {
                self.rename_someone();
            }
            // Nothing to show or keep in ours: the bestiary counts what is
            // fought, a lost defence plays its own scene, and the rest is
            // housekeeping of the original's engine.
            n if ["図鑑登録：", "ゲームオーバー設定：", "Entity更新状態：", "宝箱リセット：", "甲板で常時爆発：", "バトルデータ復元："].iter().any(|p| n.starts_with(p)) => {}
            "図鑑登録" | "ゲームオーバー設定" | "アドバタイズデモフラグを設定" | "Entity更新状態" | "宝箱リセット" | "GPSの対象をプレイヤーに" | "GPSの対象をブラックジャック号に" | "甲板で常時爆発" | "飛空艇着陸時演出開始" | "ダリルの墓" | "夢のダンジョン" | "幻獣界フィルターをかける" | "ラストバトルの崖カラー変更" | "芝居のセリフ練習メッセージ表示" | "バトルデータ復元" | "コマンド追加" | "アビリティ習得" => {}
            n if n.starts_with("煙エフェクト追従") || n.starts_with("非同期マップマネージャー") || n.starts_with("エンディング用") => {}
            // FFV's Guardian Tree: its crown with a hole round the party takes
            // the place of the whole one; its shadow goes.
            "長老の木近景：マスクあり" => {
                self.show_near(2, true);
                self.show_near(3, false);
            }
            "デスゲイズ配置" => self.place_deathgaze(),
            "長老の木影非表示" => self.show_near(1, false),
            n if n.starts_with("帝国軍陣地マスク") => self.tent_roofs(n),
            // FFV: a crystal hands out a job.
            n if n.starts_with("ジョブ開放：") => self.open_job(&n["ジョブ開放：".len()..]),
            // FFV's memories in sepia (100 uses); the "not under the black
            // colour fade" kind is the same picture here.
            n if n.starts_with("特殊セピア設定") || n.starts_with("特殊セピア(") => self.f.sepia = true,
            "特殊セピア解除" => self.f.sepia = false,
            // Known and left out: the near layer (we draw no near
            // pictures), the path of light in the dream, Owzer's painting
            // puzzle and the like, and status effect sparkles on the map.
            "近景１：表示" | "霧を表示" => self.show_near(1, true),
            "霧を非表示に" | "フェードアウト：霧" => self.show_near(1, false),
            n if n.starts_with("瓦礫の塔頂上近景変更") => self.show_near(1, !n.contains("消去")),
            n if n.starts_with("近景１") || n == "瓦礫の塔近景１スクロール" => {}
            // Something of the map's that goes on by itself every few seconds:
            // the floors that come and go in the Cave to the Sealed Gate, the
            // doors of Owzer's mansion (`Current.SetGimmickTimer...`).
            "ギミック開始：sc_e_0443" => self.f.start_gimmick("sc_e_0443_t", 3.0),
            "ギミック開始：sc_e_0444" => self.f.start_gimmick("sc_e_0444_t", 3.0),
            "ギミック開始：アウザーの館" => self.f.start_gimmick("sc_e_1063_t", 1.0),
            "ギミック解除：sc_e_0443" => self.f.gimmicks.retain(|g| g.0 != "sc_e_0443_t"),
            "ギミック解除：sc_e_0444" => self.f.gimmicks.retain(|g| g.0 != "sc_e_0444_t"),
            "ギミック解除：アウザーの館" => self.f.gimmicks.retain(|g| g.0 != "sc_e_1063_t"),
            n if n.starts_with("光の道") || n.starts_with("ギミック") || n == "状態異常エフェクト" => {}
            "屋根(開く)" => {
                self.f.show_roof = Some(false);
                self.f.roof = 0.0;
            }
            "教会：人数確認" => self.church_counts(),
            "教会：対象選択" => return self.church_asks(),
            "教会：蘇生" => self.church_revives(),
            "船の入手" => self.s.ship = Some((203, 146)),
            "カヌーの入手" => {
                self.s.canoe = true;
                self.s.give(58, 0);
            }
            "飛行船の入手" => {
                self.s.airship = Some((212, 234));
            }
            "クラスチェンジ" => self.class_change(),
            // FFV's shops opened by a person rather than a counter, tied to
            // their goods in the original's code: Tule's (the same goods as
            // its counters, groups 1 and 16), Karnak's cut-price stalls (4
            // and 19: Karnak's goods for less, one at a time) and the Great
            // Trench's (14 and 28, which no counter sells).  Matched by
            // what they sell (estimated).
            "トゥールの村：武器屋" => self.shop(1, "", ""),
            "トゥールの村：防具屋" => self.shop(16, "", ""),
            "カルナック：武器屋" => self.shop(4, "", ""),
            "カルナック：防具屋" => self.shop(19, "", ""),
            "大海溝：武器屋" => self.shop(14, "", ""),
            "大海溝：防具屋" => self.shop(28, "", ""),
            "妖精の瓶ショップ" => self.shop(37, "", ""),
            "キャラバンショップ" => self.shop(38, "", ""),
            "キー入力待ち" => self.wait_for_key(),
            "展望台を覗く" => self.look_out(),
            "エンディングメッセージ" => self.story_page(&["MSG_EPL_01", "MSG_EPL_02", "MSG_EPL_03", "MSG_EPL_04", "MSG_EPL_05", "MSG_EPL_06", "MSG_EPL_07", "MSG_EPL_08", "MSG_EPL_09", "MSG_EPL_10"]),
            "エンディング：謝辞" | "スタッフロールメッセージ" => {}
            "プロローグメッセージ" => self.prologue(),
            n if self.d.game == 3 && (n.starts_with("PRL：") || n.starts_with("OP：")) => self.prologue_line(n),
            n if self.d.game == 2 && n.starts_with("OP") => self.opening_line(n),
            n if n.contains("オープニングメッセージ") => self.opening_words(n),
            _ => {
                if std::env::var_os("FF1_TRACE").is_some() {
                    eprintln!("not handled: SysCall {name}");
                }
            }
        }
        None
    }
}
