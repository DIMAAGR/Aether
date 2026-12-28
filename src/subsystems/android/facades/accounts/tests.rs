use super::*;
use crate::android::package::authenticator::Authenticator;
use std::{fs, path::PathBuf};
use vault::accounts_dir;

const TYPE: &str = "org.auth.type";
const NAME: &str = "alice@example.invalid";
const OWNER: &str = "org.auth.own";
const OTHER: &str = "com.other.app";

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let mut id = [0u8; 8];
        crate::platforms::process::entropy(&mut id).unwrap();
        let hex: String = id.iter().map(|b| format!("{b:02x}")).collect();
        let path = std::env::temp_dir().join(format!("aether-accounts-test-{hex}"));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn vault(&self) -> Accounts {
        Accounts::at(accounts_dir(&self.0))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn account(w: &mut Writer, account_type: &str) {
    w.i32(1).string(NAME).string(account_type).i32(-1);
}

/// `package` is the authenticator of `TYPE`, or another app that sees it.
fn invoke(
    accounts: &mut Accounts,
    package: &str,
    code: u32,
    body: impl FnOnce(&mut Writer),
) -> Result<Vec<u8>, i32> {
    let types = [Registered {
        authenticator: Authenticator {
            account_type: TYPE.into(),
            package: OWNER.into(),
            label: 7,
            ..Default::default()
        },
        managed: package == OWNER,
        visible: package != "com.blind",
    }];
    let mut w = Writer::default();
    body(&mut w);
    let call = Call {
        node: ACCOUNT_NODE,
        pid: 2,
        security_context: b"",
        code,
        uid: 10_009,
        parcel: &w.bytes,
        objects: &[],
    };
    let mut request = Reader::new(&w.bytes);
    let mut reply = Writer::default();
    answer(
        accounts,
        &mut Vec::new(),
        &types,
        &call,
        package,
        &mut request,
        &mut reply,
    )
    .map(|()| reply.bytes)
    .map_err(|Refusal::Exception(exception, _)| exception)
}

fn seen(accounts: &mut Accounts, package: &str) -> i32 {
    let reply = invoke(accounts, package, GET_ACCOUNTS_AS_USER, |w| {
        w.i32(-1).i32(0).string(package);
    });
    Reader::new(&reply.unwrap()).i32().unwrap()
}

#[test]
fn empty_store_returns_empty_lists_without_touching_disk() {
    let home = Scratch::new();
    let mut accounts = home.vault();
    assert_eq!(seen(&mut accounts, OTHER), 0);
    assert!(!accounts.asks_types(GET_ACCOUNTS_AS_USER));
    // Neither what changes nothing.
    let removed = invoke(&mut accounts, OWNER, REMOVE_ACCOUNT_EXPLICITLY, |w| {
        account(w, TYPE)
    });
    assert_eq!(removed.unwrap(), 0i32.to_le_bytes());
    assert!(!accounts_dir(&home.0).exists());
}

#[test]
fn only_the_authenticator_has_the_type_even_without_the_account() {
    let home = Scratch::new();
    let mut accounts = home.vault();
    for (package, account_type) in [(OTHER, TYPE), (OWNER, "org.nobody"), (OTHER, "org.nobody")] {
        let mut refused = |code, body: &dyn Fn(&mut Writer)| {
            assert_eq!(
                invoke(&mut accounts, package, code, |w| {
                    account(w, account_type);
                    body(w);
                }),
                Err(EX_SECURITY),
                "{package} {account_type} {code}"
            );
        };
        refused(ADD_ACCOUNT_EXPLICITLY, &|w| {
            w.string("pw").i32(0).string(package);
        });
        for code in [GET_PASSWORD, CLEAR_PASSWORD, REMOVE_ACCOUNT_EXPLICITLY] {
            refused(code, &|_| {});
        }
        for code in [GET_USER_DATA, PEEK_AUTH_TOKEN, GET_ACCOUNT_VISIBILITY] {
            refused(code, &|w| {
                w.string("key");
            });
        }
        for code in [SET_USER_DATA, SET_AUTH_TOKEN] {
            refused(code, &|w| {
                w.string("key").string("value");
            });
        }
        refused(SET_ACCOUNT_VISIBILITY, &|w| {
            w.string(package).i32(VISIBILITY_VISIBLE);
        });
    }
    let absent = invoke(&mut accounts, OWNER, GET_PASSWORD, |w| account(w, TYPE));
    assert_eq!(absent.unwrap(), (-1i32).to_le_bytes());
    let unset = invoke(&mut accounts, OWNER, GET_ACCOUNT_VISIBILITY, |w| {
        account(w, TYPE);
        w.string(OTHER);
    });
    assert_eq!(
        unset.unwrap(),
        VISIBILITY_USER_MANAGED_NOT_VISIBLE.to_le_bytes()
    );
    assert!(!accounts_dir(&home.0).exists());
}

#[test]
fn authenticators_are_told_to_the_apps_that_see_them() {
    let home = Scratch::new();
    let types = |package| {
        invoke(&mut home.vault(), package, GET_AUTHENTICATOR_TYPES, |w| {
            w.i32(0);
        })
        .unwrap()
    };
    assert_eq!(types("com.blind"), 0i32.to_le_bytes());
    let told = types(OTHER);
    let mut told = Reader::new(&told);
    assert_eq!((told.i32().unwrap(), told.i32().unwrap()), (1, 1));
    assert_eq!(told.string().unwrap(), TYPE);
    assert_eq!(told.string().unwrap(), OWNER);
    assert_eq!(told.i32().unwrap(), 7);
}

#[cfg(feature = "keystore")]
fn add(accounts: &mut Accounts, password: &str) -> bool {
    let added = invoke(accounts, OWNER, ADD_ACCOUNT_EXPLICITLY, |w| {
        account(w, TYPE);
        w.string(password).i32(0).string(OWNER);
    });
    added.unwrap() == 1i32.to_le_bytes()
}

#[cfg(feature = "keystore")]
fn password(accounts: &mut Accounts) -> Option<String> {
    let reply = invoke(accounts, OWNER, GET_PASSWORD, |w| account(w, TYPE)).unwrap();
    Reader::new(&reply).nullable_string().unwrap()
}

#[cfg(feature = "keystore")]
fn set(accounts: &mut Accounts, code: u32, key: &str, value: &str) {
    invoke(accounts, OWNER, code, |w| {
        account(w, TYPE);
        w.string(key).string(value);
    })
    .unwrap();
}

#[cfg(feature = "keystore")]
#[test]
fn accounts_persist_encrypted_enforce_visibility_and_clean_up_on_owner_uninstall() {
    let home = Scratch::new();
    let secrets = ["synthetic-password-991", "synthetic-token-773"];
    let mut accounts = home.vault();
    assert!(add(&mut accounts, secrets[0]));
    assert!(
        !add(&mut accounts, "another"),
        "the account is there already"
    );
    set(&mut accounts, SET_AUTH_TOKEN, "oauth2", secrets[1]);
    assert_eq!(
        (seen(&mut accounts, OWNER), seen(&mut accounts, OTHER)),
        (1, 0)
    );
    for (visibility, count) in [
        (VISIBILITY_VISIBLE, 1),
        (VISIBILITY_NOT_VISIBLE, 0),
        (VISIBILITY_USER_MANAGED_VISIBLE, 1),
        (VISIBILITY_USER_MANAGED_NOT_VISIBLE, 0),
    ] {
        invoke(&mut accounts, OWNER, SET_ACCOUNT_VISIBILITY, |w| {
            account(w, TYPE);
            w.string(OTHER).i32(visibility);
        })
        .unwrap();
        assert_eq!(seen(&mut accounts, OTHER), count, "{visibility}");
    }
    for file in ["index.tsv", "secrets.bin"] {
        let bytes = fs::read(accounts_dir(&home.0).join(file)).unwrap();
        for secret in secrets {
            assert!(!bytes.windows(secret.len()).any(|w| w == secret.as_bytes()));
        }
    }

    let mut reloaded = home.vault();
    let key = (TYPE.to_owned(), NAME.to_owned());
    assert_eq!(password(&mut reloaded).as_deref(), Some(secrets[0]));
    let token = reloaded.token(&key, "oauth2").unwrap();
    assert_eq!(token.as_deref(), Some(secrets[1]));
    // Whoever has the token may say that it is no longer good.
    invoke(&mut reloaded, OTHER, INVALIDATE_AUTH_TOKEN, |w| {
        w.string(TYPE).string(secrets[1]);
    })
    .unwrap();
    assert_eq!(reloaded.token(&key, "oauth2").unwrap(), None);

    let kinds = |news: Vec<AccountRecord>| news.len();
    reloaded.take_news();
    // What another session does is news here. A silent change is not.
    set(&mut accounts, SET_USER_DATA, "field", "value");
    reloaded.read().unwrap();
    assert_eq!(kinds(reloaded.take_news()), 0);
    invoke(&mut accounts, OWNER, SET_PASSWORD, |w| {
        account(w, TYPE);
        w.string("changed");
    })
    .unwrap();
    reloaded.read().unwrap();
    assert_eq!(kinds(reloaded.take_news()), 2, "as it was and as it is");

    assert_eq!(remove_by_owner(&home.0, OTHER).unwrap(), 0);
    assert_eq!(remove_by_owner(&home.0, OWNER).unwrap(), 1);
    assert_eq!(seen(&mut reloaded, OWNER), 0);
    assert!(!accounts_dir(&home.0).join("secrets.bin").exists());
}

/// Each open app has a copy of its own.
#[cfg(feature = "keystore")]
#[test]
fn two_sessions_do_not_undo_each_other() {
    let home = Scratch::new();
    let (mut one, mut two) = (home.vault(), home.vault());
    assert!(add(&mut one, "first"));
    assert_eq!(password(&mut two).as_deref(), Some("first"));
    set(&mut one, SET_USER_DATA, "a", "1");
    set(&mut two, SET_USER_DATA, "b", "2");
    set(&mut one, SET_USER_DATA, "c", "3");
    let records = home.vault();
    let mut records = records;
    let data = &records.read().unwrap()[&(TYPE.to_owned(), NAME.to_owned())].user_data;
    assert_eq!(data.keys().collect::<Vec<_>>(), ["a", "b", "c"]);
}

#[cfg(feature = "keystore")]
#[test]
fn secrets_that_cannot_be_read_are_told_and_never_erased() {
    let home = Scratch::new();
    assert!(add(&mut home.vault(), "first"));
    let path = accounts_dir(&home.0).join("secrets.bin");
    let mut damaged = fs::read(&path).unwrap();
    *damaged.last_mut().unwrap() ^= 1;
    fs::write(&path, &damaged).unwrap();
    let mut accounts = home.vault();
    let read = invoke(&mut accounts, OWNER, GET_PASSWORD, |w| account(w, TYPE));
    assert_eq!(read, Err(EX_ILLEGAL_STATE));
    let written = invoke(&mut accounts, OWNER, SET_USER_DATA, |w| {
        account(w, TYPE);
        w.string("a").string("1");
    });
    assert_eq!(written, Err(EX_ILLEGAL_STATE));
    assert!(remove_account(&home.0, TYPE, "somebody else").is_err());
    assert_eq!(fs::read(&path).unwrap(), damaged);
}

/// The packages come in the map of `addAccountExplicitlyWithVisibility`.
#[cfg(feature = "keystore")]
#[test]
fn an_account_is_added_with_who_sees_it() {
    let home = Scratch::new();
    let mut accounts = home.vault();
    let place = |accounts: &mut Accounts, target: &str, visibility| {
        invoke(accounts, OWNER, ADD_ACCOUNT_WITH_VISIBILITY, |w| {
            account(w, TYPE);
            w.i32(-1).i32(0).i32(1);
            w.i32(VAL_STRING)
                .string(target)
                .i32(VAL_INTEGER)
                .i32(visibility);
            w.string(OWNER);
        })
    };
    // Neither a value that does not exist nor a name that breaks the store.
    assert_eq!(place(&mut accounts, OTHER, 5), Err(EX_ILLEGAL_ARGUMENT));
    assert_eq!(place(&mut accounts, "a=1,b", 1), Err(EX_ILLEGAL_ARGUMENT));
    assert_eq!(seen(&mut accounts, OWNER), 0);
    place(&mut accounts, OTHER, VISIBILITY_VISIBLE).unwrap();
    assert_eq!(seen(&mut accounts, OTHER), 1);
    let told = invoke(&mut accounts, OWNER, GET_PACKAGES_AND_VISIBILITY, |w| {
        account(w, TYPE);
    })
    .unwrap();
    let told = visibilities(&mut Reader::new(&told)).unwrap();
    assert_eq!(told, [(OTHER.to_owned(), VISIBILITY_VISIBLE)]);
    for code in [GET_PACKAGES_AND_VISIBILITY, GET_PREVIOUS_NAME] {
        let blind = invoke(&mut accounts, "com.blind", code, |w| account(w, TYPE));
        let nothing = Ok((-1i32).to_le_bytes().to_vec());
        let refused = if code == GET_PREVIOUS_NAME {
            nothing
        } else {
            Err(EX_SECURITY)
        };
        assert_eq!(blind, refused);
    }
    let foreign = invoke(&mut accounts, OTHER, GET_ACCOUNTS_AND_VISIBILITY, |w| {
        w.string(OTHER).string(TYPE);
    });
    assert_eq!(foreign, Err(EX_SECURITY));
}

#[test]
fn what_the_user_allows_survives_any_text_and_goes_with_the_app_or_the_account() {
    let home = Scratch::new();
    let dir = accounts_dir(&home.0);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("index.tsv"),
        format!("{TYPE}\tuser\t{OWNER}\t{OTHER}=1\t0\t\n"),
    )
    .unwrap();
    let key = (TYPE.to_owned(), "user".to_owned());
    let kinds = ["oauth2:a b,c=d", "100%\tção\r\n", ""];
    let mut accounts = Accounts::at(dir.clone());
    for kind in kinds {
        accounts
            .change(|records| {
                let grants = &mut records.get_mut(&key).unwrap().token_grants;
                io::Result::Ok(grants.insert((OTHER.to_owned(), kind.to_owned())))
            })
            .unwrap();
    }
    let mut listed: Vec<_> = list_token_grants(&home.0).unwrap();
    listed.sort_by(|a, b| b.token_type.cmp(&a.token_type));
    let mut expected = kinds.to_vec();
    expected.sort_by(|a, b| b.cmp(a));
    let found: Vec<_> = listed
        .iter()
        .map(|grant| grant.token_type.as_str())
        .collect();
    assert_eq!(found, expected);
    assert!(
        listed
            .iter()
            .all(|grant| grant.package == OTHER && grant.name == "user")
    );

    assert_eq!(revoke_tokens(&home.0, TYPE, "user", OWNER).unwrap(), 0);
    assert_eq!(revoke_tokens(&home.0, TYPE, "user", OTHER).unwrap(), 3);
    assert!(list_token_grants(&home.0).unwrap().is_empty());
    let grant = (OTHER.to_owned(), "kind".to_owned());
    accounts
        .change(|records| {
            io::Result::Ok(
                records
                    .get_mut(&key)
                    .unwrap()
                    .token_grants
                    .insert(grant.clone()),
            )
        })
        .unwrap();
    // The app is gone. A later one with its name starts with nothing.
    assert_eq!(remove_by_owner(&home.0, OTHER).unwrap(), 0);
    assert!(list_token_grants(&home.0).unwrap().is_empty());
    let left = accounts.read().unwrap().get(&key).unwrap();
    assert!(left.visibility.is_empty() && left.owner_package == OWNER);
}

#[test]
fn the_user_shows_and_hides_an_account_but_not_against_its_authenticator() {
    let home = Scratch::new();
    let mut accounts = home.vault();
    invoke(&mut accounts, OWNER, ADD_ACCOUNT_EXPLICITLY, |w| {
        account(w, TYPE);
        w.i32(-1).i32(0).string(OWNER);
    })
    .unwrap();
    let set = |package: &str, shown| set_shown(&home.0, TYPE, NAME, package, shown);
    assert_eq!(seen(&mut accounts, OTHER), 0);
    assert_eq!(set(OTHER, true).unwrap(), Some(()));
    assert_eq!(seen(&mut accounts, OTHER), 1);
    assert_eq!(seen(&mut accounts, "dev.third"), 0, "only for that app");
    assert_eq!(set(OTHER, false).unwrap(), Some(()));
    assert_eq!(seen(&mut accounts, OTHER), 0);

    assert_eq!(set_shown(&home.0, TYPE, "nobody", OTHER, true).unwrap(), None);
    assert!(set(OWNER, false).is_err() && set("a.b=1", true).is_err());
    assert!(set(LEGACY_NOT_VISIBLE, true).is_err(), "not for every app");
    let key = (TYPE.to_owned(), NAME.to_owned());
    for (decided, shown) in [(VISIBILITY_NOT_VISIBLE, true), (VISIBILITY_VISIBLE, false)] {
        accounts
            .change(|records| {
                let visibility = &mut records.get_mut(&key).unwrap().visibility;
                io::Result::Ok(visibility.insert(OTHER.to_owned(), decided))
            })
            .unwrap();
        assert!(set(OTHER, shown).is_err());
        assert_eq!(seen(&mut accounts, OTHER), usize::from(!shown) as _);
    }
}

/// A real app asks for one token with more than 512 bytes of scopes.
#[cfg(feature = "keystore")]
#[test]
fn a_long_token_type_is_kept_and_one_without_end_is_refused() {
    let home = Scratch::new();
    let mut accounts = home.vault();
    assert!(add(&mut accounts, "first"));
    let mut put = |key: &str| {
        invoke(&mut accounts, OWNER, SET_USER_DATA, |w| {
            account(w, TYPE);
            w.string(key).string("1");
        })
        .map(|_| ())
    };
    let scopes = "oauth2:https://example.invalid/scope ".repeat(20);
    assert_eq!(put(&scopes), Ok(()));
    assert_eq!(put(&"a".repeat(8193)), Err(EX_ILLEGAL_ARGUMENT));
    assert_eq!(put(""), Err(EX_ILLEGAL_ARGUMENT));
    // It is still there for the next session.
    let read = invoke(&mut home.vault(), OWNER, GET_USER_DATA, |w| {
        account(w, TYPE);
        w.string(&scopes);
    });
    let read = read.unwrap();
    assert_eq!(Reader::new(&read).nullable_string().unwrap().as_deref(), Some("1"));
}
