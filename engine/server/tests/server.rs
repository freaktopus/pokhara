//! The whole server over real sockets: two players register, meet in a world, see each other's
//! poses, chat, score, and find their rupees and scores again after a restart.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct Server {
    url: String,
    stop: oneshot::Sender<()>,
    done: tokio::task::JoinHandle<()>,
}

async fn start(db: &Path) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    let (stop, stopped) = oneshot::channel::<()>();
    let config = saptara_server::Config {
        content: Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content"),
        db: db.to_path_buf(),
    };
    let done = tokio::spawn(async move {
        saptara_server::serve(listener, config, async {
            let _ = stopped.await;
        })
        .await
        .unwrap();
    });
    Server { url, stop, done }
}

impl Server {
    async fn stop(self) {
        let _ = self.stop.send(());
        self.done.await.unwrap();
    }
}

async fn connect(url: &str) -> Ws {
    tokio_tungstenite::connect_async(url).await.unwrap().0
}

async fn send(ws: &mut Ws, v: Value) {
    ws.send(Message::Text(v.to_string().into())).await.unwrap();
}

/// The next message of type `t`, skipping the others (snapshots arrive all the time).
async fn expect(ws: &mut Ws, t: &str) -> Value {
    let wait = async {
        loop {
            match ws.next().await {
                Some(Ok(Message::Text(text))) => {
                    let v: Value = serde_json::from_str(&text).unwrap();
                    if v["t"] == t {
                        return v;
                    }
                }
                Some(Ok(_)) => {}
                other => panic!("connection ended while waiting for {t}: {other:?}"),
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(5), wait).await.unwrap_or_else(|_| panic!("no {t} within 5 s"))
}

/// Player `id`'s record in the next snapshot that has one, as numbers.
async fn seen(ws: &mut Ws, id: &Value) -> Vec<f64> {
    loop {
        let snap = expect(ws, "snap").await;
        if let Some(p) = snap["players"].as_array().unwrap().iter().find(|p| p[0] == *id) {
            return p.as_array().unwrap().iter().map(|n| n.as_f64().unwrap()).collect();
        }
    }
}

/// Waits for the server to close the connection; the close reason, if it gave one.
async fn closed(ws: &mut Ws) -> String {
    let wait = async {
        loop {
            match ws.next().await {
                Some(Ok(Message::Close(frame))) => return frame.map(|f| f.reason.to_string()).unwrap_or_default(),
                Some(Ok(_)) => {}
                None | Some(Err(_)) => return String::new(),
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(5), wait).await.expect("the server should close the connection")
}

fn temp_db() -> PathBuf {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    std::env::temp_dir().join(format!("saptara-test-{}-{nanos}.db", std::process::id()))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn players_meet_chat_score_and_persist() {
    let db = temp_db();
    let server = start(&db).await;
    let mut asha = connect(&server.url).await;
    let mut bikash = connect(&server.url).await;

    send(&mut asha, json!({ "t": "register", "name": "Asha", "password": "momo-lover-1" })).await;
    let welcome = expect(&mut asha, "welcome").await;
    let asha_id = welcome["id"].clone();
    let token = welcome["token"].as_str().unwrap().to_string();
    assert_eq!(token.len(), 64);
    assert_eq!(expect(&mut asha, "rupees").await, json!({ "t": "rupees", "total": 0, "delta": 0, "why": "welcome" }));

    send(&mut bikash, json!({ "t": "register", "name": "ASHA", "password": "momo-lover-1" })).await;
    assert_eq!(expect(&mut bikash, "error").await["code"], "name_taken");
    send(&mut bikash, json!({ "t": "register", "name": "Bikash", "password": "short" })).await;
    assert_eq!(expect(&mut bikash, "error").await["code"], "bad_password");
    send(&mut bikash, json!({ "t": "register", "name": "Bikash", "password": "lake-phewa-2" })).await;
    let bikash_id = expect(&mut bikash, "welcome").await["id"].clone();

    send(&mut asha, json!({ "t": "worlds" })).await;
    let worlds = expect(&mut asha, "worlds").await;
    assert_eq!(worlds["list"].as_array().unwrap().len(), 6);
    assert_eq!(worlds["list"][0], json!({ "id": "phewa", "players": 0, "cap": 40 }));

    send(&mut asha, json!({ "t": "join", "world": "phewa" })).await;
    assert_eq!(expect(&mut asha, "joined").await, json!({ "t": "joined", "world": "phewa", "players": [] }));
    send(&mut bikash, json!({ "t": "join", "world": "phewa" })).await;
    let joined = expect(&mut bikash, "joined").await;
    assert_eq!(joined["players"], json!([{ "id": asha_id, "name": "Asha", "stamps": 0, "r": 0, "look": null }]));
    assert_eq!(expect(&mut asha, "enter").await, json!({ "t": "enter", "id": bikash_id, "name": "Bikash", "stamps": 0, "r": 0, "look": null }));

    // Poses come back to the others as snapshots.
    send(&mut asha, json!({ "t": "pose", "x": 12.345, "y": 801, "z": -40, "h": 1.5, "v": 3, "s": 1.2, "e": 1 })).await;
    send(&mut bikash, json!({ "t": "pose", "x": 15, "y": 801, "z": -42, "h": 0, "v": 0, "s": 6, "e": 0 })).await;
    assert_eq!(seen(&mut bikash, &asha_id).await, [asha_id.as_f64().unwrap(), 12.35, 801.0, -40.0, 1.5, 3.0, 1.2, 1.0]);
    assert_eq!(seen(&mut asha, &bikash_id).await[1], 15.0);

    // A new motorbike and car are told once, to everyone.
    let pose = |r: u8| json!({ "t": "pose", "x": 12, "y": 801, "z": -40, "h": 1.5, "v": 0, "s": 1.2, "e": 0, "r": r });
    for r in [36, 36, 3] {
        send(&mut asha, pose(r)).await;
    }
    for r in [36, 3] {
        assert_eq!(expect(&mut bikash, "ride").await, json!({ "t": "ride", "id": asha_id, "r": r }));
    }

    // Clothes: one that content/wardrobe.json doesn't have is dropped; a real change reaches the others, and newcomers.
    send(&mut asha, json!({ "t": "look", "look": [200, 0, 0, 0, 0] })).await;
    send(&mut asha, json!({ "t": "look", "look": [12, 1, 2, 0, 4] })).await;
    assert_eq!(expect(&mut bikash, "look").await, json!({ "t": "look", "id": asha_id, "look": [12, 1, 2, 0, 4] }));
    send(&mut bikash, json!({ "t": "join", "world": "phewa" })).await;
    assert_eq!(expect(&mut bikash, "joined").await["players"][0]["look"], json!([12, 1, 2, 0, 4]));

    // Safe chat: a phrase that isn't in content/phrases.json is dropped; a real one reaches everyone.
    send(&mut asha, json!({ "t": "say", "phrase": 9999 })).await;
    send(&mut asha, json!({ "t": "say", "phrase": 1 })).await;
    assert_eq!(expect(&mut bikash, "said").await, json!({ "t": "said", "id": asha_id, "phrase": 1 }));
    assert_eq!(expect(&mut asha, "said").await["phrase"], 1);

    // Scores: impossible runs are refused, real ones pay and make the board.
    send(&mut asha, json!({ "t": "score", "game": "ring_flight", "time": 20, "rings": 30 })).await;
    assert_eq!(expect(&mut asha, "error").await["code"], "bad_score");
    send(&mut asha, json!({ "t": "score", "game": "ring_flight", "time": 61.5, "rings": 20, "total": 20 })).await;
    assert_eq!(
        expect(&mut asha, "rupees").await,
        json!({ "t": "rupees", "total": 175, "delta": 175, "why": "ring_flight" })
    );
    assert_eq!(expect(&mut asha, "board").await, json!({ "t": "board", "game": "ring_flight", "top": [["Asha", 61.5, 20]] }));

    // Garbage never takes the server down; an oversized message closes that connection.
    let mut junk = connect(&server.url).await;
    for text in [
        "",
        "not json",
        "{}",
        "[]",
        "null",
        r#"{"t":"pose"}"#,
        r#"{"t":"pose","x":"1","y":0,"z":0,"h":0,"v":0,"s":0,"e":0}"#,
        r#"{"t":"say","phrase":-1}"#,
        r#"{"t":"score","game":"ring_flight","time":1e999,"rings":1}"#,
        r#"{"t":"nope"}"#,
        r#"{"t":"join","world":"phewa"}"#,
        r#"{"t":"register","name":"\u0000\u0000\u0000","password":"x"}"#,
    ] {
        junk.send(Message::Text(text.into())).await.unwrap();
    }
    junk.send(Message::Binary(vec![0xff; 16].into())).await.unwrap();
    assert_eq!(expect(&mut junk, "error").await["code"], "not_signed_in");
    assert_eq!(expect(&mut junk, "error").await["code"], "bad_name");
    let _ = junk.send(Message::Text("x".repeat(5000).into())).await;
    closed(&mut junk).await;

    // Flooding poses far past 20 a second gets a connection closed.
    let mut flood = connect(&server.url).await;
    let pose = json!({ "t": "pose", "x": 0, "y": 0, "z": 0, "h": 0, "v": 3, "s": 0, "e": 0 }).to_string();
    for _ in 0..200 {
        if flood.send(Message::Text(pose.clone().into())).await.is_err() {
            break;
        }
    }
    assert_eq!(closed(&mut flood).await, "too many bad messages");

    send(&mut asha, json!({ "t": "worlds" })).await;
    assert_eq!(expect(&mut asha, "worlds").await["list"][0]["players"], 2);

    bikash.close(None).await.unwrap();
    assert_eq!(expect(&mut asha, "leave").await, json!({ "t": "leave", "id": bikash_id, "name": "Bikash" }));
    server.stop().await;

    // A restart on the same database keeps accounts, sessions, rupees and scores.
    let server = start(&db).await;
    let mut asha = connect(&server.url).await;
    send(&mut asha, json!({ "t": "resume", "token": token })).await;
    let welcome = expect(&mut asha, "welcome").await;
    assert_eq!((welcome["name"].as_str(), welcome["rupees"].as_i64()), (Some("Asha"), Some(175)));
    send(&mut asha, json!({ "t": "join", "world": "phewa" })).await;
    send(&mut asha, json!({ "t": "board", "game": "ring_flight" })).await;
    assert_eq!(expect(&mut asha, "board").await["top"], json!([["Asha", 61.5, 20]]));

    // Signing in elsewhere ends the older connection.
    let mut again = connect(&server.url).await;
    send(&mut again, json!({ "t": "login", "name": "asha", "password": "wrong-password" })).await;
    assert_eq!(expect(&mut again, "error").await["code"], "bad_login");
    send(&mut again, json!({ "t": "login", "name": "asha", "password": "momo-lover-1" })).await;
    assert_eq!(expect(&mut again, "welcome").await["rupees"], 175);
    assert_eq!(closed(&mut asha).await, "signed in elsewhere");

    server.stop().await;
    for end in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{end}", db.display()));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_players_share_a_board_and_one_comes_back_to_it() {
    let db = temp_db();
    let server = start(&db).await;
    let mut asha = connect(&server.url).await;
    let mut bikash = connect(&server.url).await;
    let mut token = String::new();
    for (ws, name) in [(&mut asha, "Asha"), (&mut bikash, "Bikash")] {
        send(ws, json!({ "t": "sit", "game": "baghchal" })).await;
        assert_eq!(expect(ws, "error").await["code"], "not_signed_in");
        send(ws, json!({ "t": "register", "name": name, "password": "momo-lover-1" })).await;
        token = expect(ws, "welcome").await["token"].as_str().unwrap().to_string();
        send(ws, json!({ "t": "join", "world": "phewa" })).await;
        expect(ws, "joined").await;
    }
    send(&mut asha, json!({ "t": "sit", "game": "baghchal" })).await;
    let room = expect(&mut asha, "room").await["room"].clone();
    assert_eq!(expect(&mut bikash, "rooms").await["list"][0], json!({ "room": room, "game": "baghchal", "names": ["Asha"], "open": true }));
    send(&mut asha, json!({ "t": "invite", "id": 0 })).await;
    assert_eq!(expect(&mut bikash, "invited").await, json!({ "t": "invited", "room": room, "game": "baghchal", "name": "Asha" }));
    send(&mut bikash, json!({ "t": "sit", "game": "baghchal", "room": room })).await;
    assert_eq!(expect(&mut bikash, "room").await["seats"].as_array().unwrap().len(), 2);

    // A round of kites is flown again by the server, and can't be over before it has been flown.
    send(&mut asha, json!({ "t": "flown", "log": "AA".repeat(1500) })).await;
    assert_eq!(expect(&mut asha, "error").await["code"], "bad_score", "no round begun");
    send(&mut asha, json!({ "t": "fly" })).await;
    assert!(expect(&mut asha, "fly").await["seed"].is_u64());
    send(&mut asha, json!({ "t": "flown", "log": "AA".repeat(1500) })).await;
    assert_eq!(expect(&mut asha, "error").await["code"], "bad_score", "too soon");

    // Two who fly at the same time are in one sky, whoever began first.
    for ws in [&mut asha, &mut bikash] {
        send(ws, json!({ "t": "fly" })).await;
        assert_eq!(expect(ws, "fly").await["sky"], true);
    }
    send(&mut asha, json!({ "t": "kite", "x": 2.5, "y": 13 })).await;
    let kite = expect(&mut bikash, "kite").await;
    assert_eq!((&kite["x"], &kite["y"]), (&json!(2.5), &json!(13.0)));

    // Bikash has the tigers: he can't move first, and nobody can claim rupees for a game.
    send(&mut bikash, json!({ "t": "play", "m": [0, 1] })).await;
    assert_eq!(expect(&mut bikash, "room").await["state"]["log"], json!([]));
    send(&mut bikash, json!({ "t": "score", "game": "baghchal", "time": 60, "rings": 3 })).await;
    assert_eq!(expect(&mut bikash, "error").await["code"], "bad_score");
    send(&mut asha, json!({ "t": "play", "m": [25, 1] })).await;
    assert_eq!(expect(&mut bikash, "play").await["m"], json!([25, 1]));

    // His connection drops; the seat waits, and the board is as he left it.
    drop(bikash);
    loop {
        if expect(&mut asha, "room").await["seats"][1]["here"] == false {
            break;
        }
    }
    let mut bikash = connect(&server.url).await;
    send(&mut bikash, json!({ "t": "resume", "token": token })).await;
    send(&mut bikash, json!({ "t": "join", "world": "phewa" })).await;
    send(&mut bikash, json!({ "t": "sit", "game": "baghchal", "room": room })).await;
    assert_eq!(expect(&mut bikash, "room").await["state"]["log"], json!([[25, 1]]));
    send(&mut bikash, json!({ "t": "play", "m": [0, 2] })).await;
    assert_eq!(expect(&mut asha, "play").await["m"], json!([0, 2]));

    send(&mut asha, json!({ "t": "rise" })).await;
    assert_eq!(expect(&mut bikash, "over").await["result"], json!([1, 1]));
    server.stop().await;
    let _ = std::fs::remove_file(&db);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn passports_merge_and_stamps_pay_once_where_they_are_earned() {
    let db = temp_db();
    let server = start(&db).await;
    let mut asha = connect(&server.url).await;
    send(&mut asha, json!({ "t": "stamp", "stamp": "kahun" })).await;
    assert_eq!(expect(&mut asha, "error").await["code"], "not_signed_in");
    send(&mut asha, json!({ "t": "register", "name": "Asha", "password": "momo-lover-1" })).await;
    let asha_id = expect(&mut asha, "welcome").await["id"].clone();

    // Stamps from playing alone come along, without rupees; made-up ones and dates from the future don't.
    send(&mut asha, json!({ "t": "passport", "stamps": [["hemja", 1_790_000_000], ["moon", 1_790_000_000], ["kahun", 99_999_999_999i64]] })).await;
    let mine = expect(&mut asha, "passport").await;
    let rows = mine["stamps"].as_array().unwrap();
    assert_eq!(rows[0], json!(["hemja", 1_790_000_000, false]));
    assert_eq!((rows.len(), rows[1][0].as_str()), (2, Some("kahun")));
    assert!(rows[1][1].as_i64().unwrap() < 99_999_999_999);

    send(&mut asha, json!({ "t": "join", "world": "phewa" })).await;
    let mut bikash = connect(&server.url).await;
    send(&mut bikash, json!({ "t": "register", "name": "Bikash", "password": "lake-phewa-2" })).await;
    expect(&mut bikash, "welcome").await;
    send(&mut bikash, json!({ "t": "join", "world": "phewa" })).await;
    assert_eq!(expect(&mut bikash, "joined").await["players"], json!([{ "id": asha_id, "name": "Asha", "stamps": 0, "r": 0, "look": null }]), "her word alone counts for nobody else");

    // No pose yet, or a pose across town: no stamp.
    send(&mut asha, json!({ "t": "stamp", "stamp": "sarangkot" })).await;
    assert_eq!(expect(&mut asha, "error").await["code"], "bad_stamp");
    let (x, z) = saptara_server::rules::to_ground([83.9487114, 28.246151], [83.9, 28.29]);
    let pose = |x: f64| json!({ "t": "pose", "x": x, "y": 1590, "z": z, "h": 0, "v": 0, "s": 3, "e": 0 });
    send(&mut asha, pose(x + 900.0)).await;
    send(&mut asha, json!({ "t": "stamp", "stamp": "sarangkot" })).await;
    assert_eq!(expect(&mut asha, "error").await["code"], "bad_stamp");

    // Saying to be there isn't enough either: it takes a ride. A sham pose earns nothing, however often it's sent.
    send(&mut asha, pose(x + 20.0)).await;
    send(&mut asha, json!({ "t": "stamp", "stamp": "sarangkot" })).await;
    assert_eq!(expect(&mut asha, "error").await["code"], "bad_stamp");
    for k in 0..24 {
        send(&mut asha, pose(x + 43.0 - f64::from(k))).await;
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    // There: stamped, paid once, and the neighbours see the count go up.
    send(&mut asha, pose(x + 20.0)).await;
    send(&mut asha, json!({ "t": "stamp", "stamp": "sarangkot" })).await;
    assert_eq!(expect(&mut asha, "stamped").await["stamp"], "sarangkot");
    assert_eq!(expect(&mut asha, "rupees").await, json!({ "t": "rupees", "total": 20, "delta": 20, "why": "stamp" }));
    assert_eq!(expect(&mut bikash, "stamps").await, json!({ "t": "stamps", "id": asha_id, "n": 1 }));
    send(&mut asha, json!({ "t": "stamp", "stamp": "sarangkot" })).await;
    expect(&mut asha, "stamped").await;
    send(&mut asha, json!({ "t": "passport", "stamps": [] })).await;
    let mine = expect(&mut asha, "passport").await;
    assert_eq!(mine["stamps"].as_array().unwrap().iter().filter(|r| r[2] == true).count(), 1);
    assert_eq!(mine["best"], Value::Null);

    // On another computer, with a book of its own from playing alone: both end up with everything, paid stays paid.
    let mut other = connect(&server.url).await;
    send(&mut other, json!({ "t": "login", "name": "Asha", "password": "momo-lover-1" })).await;
    assert_eq!(expect(&mut other, "welcome").await["rupees"], 20);
    let theirs = json!([["hemja", 1_780_000_000], ["matepani", 1_785_000_000], ["sarangkot", 1_788_000_000]]);
    send(&mut other, json!({ "t": "passport", "stamps": theirs })).await;
    let all = expect(&mut other, "passport").await;
    let ids: Vec<_> = all["stamps"].as_array().unwrap().iter().map(|r| (r[0].as_str().unwrap(), r[2] == true)).collect();
    assert_eq!(ids, [("hemja", false), ("matepani", false), ("sarangkot", true), ("kahun", false)]);

    server.stop().await;
    for end in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{end}", db.display()));
    }
}
