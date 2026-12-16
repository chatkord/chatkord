//! What a timeline of a thousand messages costs the window each time one is told: its rows built again, the heights
//! kept to them, the row in view followed and the rows to build picked. Its own binary, timed alone.
#![allow(clippy::expect_used, clippy::panic, reason = "tests: a failed step is the test failing")]

mod timing {
    use chat::{Author, Body, Heights, Message, MessageId, Page, Row, RowKey, Scroll, TimeZone, Timeline};
    use std::time::Duration;
    use terms::MemberId;

    /// What one told message may cost the window at most, a thousand held, unoptimised as the gate builds it: half a
    /// 60 Hz frame, of this thread's own processor time, so other processes' load does not move it. Measured in the
    /// commit that set it, with what an optimised build takes.
    const BUDGET: Duration = Duration::from_millis(8);

    /// This thread's own processor time, which other processes' load does not move.
    mod cpu {
        use std::time::Duration;

        #[cfg(unix)]
        pub(super) fn thread() -> Duration {
            use rustix::time::{ClockId, clock_gettime};
            let at = clock_gettime(ClockId::ThreadCPUTime);
            Duration::new(u64::try_from(at.tv_sec).unwrap_or(0), u32::try_from(at.tv_nsec).unwrap_or(0))
        }

        #[cfg(windows)]
        #[expect(unsafe_code, reason = "the thread's times come from the OS call")]
        pub(super) fn thread() -> Duration {
            use windows_sys::Win32::Foundation::FILETIME;
            use windows_sys::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};
            let (mut made, mut left, mut kernel, mut user) =
                (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
            // SAFETY: the call takes nothing and returns a pseudo-handle that is always valid.
            let thread = unsafe { GetCurrentThread() };
            // SAFETY: the four pointers are to live locals.
            let read = unsafe { GetThreadTimes(thread, &raw mut made, &raw mut left, &raw mut kernel, &raw mut user) };
            assert_ne!(read, 0, "the thread's times are readable");
            let ticks = |time: FILETIME| (u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime)) * 100;
            Duration::from_nanos(ticks(kernel) + ticks(user))
        }
    }

    fn message(place: u64, author: &MemberId) -> Message {
        Message {
            id: MessageId::parse(&format!("m{place}")).expect("an id"),
            author: Author::Member(author.clone()),
            place,
            revision: place,
            body: Some(Body::plain("a line of chat, about as long as most are")),
            created_at: 1_763_035_200 + i64::try_from(place).expect("small") * 61,
            edited_at: None,
            attachments: Vec::new(),
            reply: None,
            mention_author: false,
            reactions: Vec::new(),
            mine: Vec::new(),
            pinned_at: None,
            thread: None,
            preview: None,
        }
    }

    #[test]
    fn a_thousand_messages_are_rowed_and_windowed_in_budget() {
        let (ada, bo) = (MemberId::parse("ada").expect("an id"), MemberId::parse("bo").expect("an id"));
        let author = |place: u64| if place.is_multiple_of(3) { &bo } else { &ada };
        let messages = (1..=1_000).map(|place| message(place, author(place))).collect();
        let mut timeline = Timeline::from_page(Page { messages, older: true, newer: false, revision: 1_000 });
        let zone = TimeZone::UTC;
        let mut heights = Heights::new(44.0);
        let keys: Vec<RowKey> = chat::rows(&timeline, &zone).iter().map(Row::key).collect();
        for (at, row) in keys.iter().enumerate() {
            heights.measured(row.clone(), if at.is_multiple_of(7) { 88.0 } else { 44.0 });
        }
        let scroll = heights.scroll(&keys, 5_000.0);
        assert!(matches!(scroll, Scroll::At { .. }), "{scroll:?}");
        const TOLD: u32 = 200;
        // The clock ticks coarsely on Windows, so the whole run is read once and shared out, never one step at a time.
        let started = cpu::thread();
        for place in 1_001..1_001 + u64::from(TOLD) {
            timeline.told(message(place, author(place)));
            let keys: Vec<RowKey> = chat::rows(&timeline, &zone).iter().map(Row::key).collect();
            heights.retain(&keys);
            let from_end = heights.distance(&keys, &scroll).expect("the row in view is held");
            let built = heights.window_keeping(&keys, from_end, 900.0, 600.0, &[]);
            assert!(built.end > built.first, "rows are built");
        }
        let each = (cpu::thread() - started) / TOLD;
        assert!(each < BUDGET, "a told message cost {each:?} of processor time against {BUDGET:?}, a thousand held");
    }
}
