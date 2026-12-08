// The phone's player's calls and events as the plugin's channel carries them (lib/engine/phone.dart;
// P6 step 6). No engine runs: the generated classes are plain Dart.

import 'dart:async';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show Uint8List;
import 'package:flutter_test/flutter_test.dart';
import 'package:jackbird/engine/phone.dart';
import 'package:jackbird/src/rust/api/phone.dart';

/// `call` as `method` with `arguments` (compared deeply: a record's maps are not).
void sent(PhoneCall call, String method, Object? arguments) {
  final (name, given) = phoneMethod(call);
  expect(name, method);
  expect(given, arguments);
}

void main() {
  test("the engine's calls, as the plugin's methods and arguments", () {
    // Its tags and cover, for the notification and the lock screen (P7 step 9c).
    const song = PhoneSong(
      key: 'r:A/One.flac',
      url: '/data/songs/One.flac',
      title: 'One Song',
      artist: 'An Artist',
      album: 'An Album',
      cover: 'data:image/jpeg;base64,/9j/',
    );
    sent(const PhoneCall.setQueue(songs: [song], at: 12, play: true), 'setQueue', {
      'songs': [
        {
          'key': 'r:A/One.flac',
          'url': '/data/songs/One.flac',
          'title': 'One Song',
          'artist': 'An Artist',
          'album': 'An Album',
          'cover': 'data:image/jpeg;base64,/9j/',
        },
      ],
      'at': 12.0,
      'play': true,
    });
    // None known: the file's name, nothing else.
    const bare = PhoneSong(key: 'r:Two.mp3', url: '/s/Two.mp3', title: 'Two', artist: '', album: '');
    sent(const PhoneCall.setUpcoming(songs: [bare]), 'setUpcoming', {
      'songs': [
        {'key': 'r:Two.mp3', 'url': '/s/Two.mp3', 'title': 'Two', 'artist': '', 'album': '', 'cover': null},
      ],
    });
    sent(const PhoneCall.setUpcoming(songs: []), 'setUpcoming', {'songs': <Object>[]});
    sent(const PhoneCall.play(), 'play', null);
    sent(const PhoneCall.pause(), 'pause', null);
    sent(const PhoneCall.seek(seconds: 5), 'seek', {'seconds': 5.0});
    sent(const PhoneCall.stop(), 'stop', null);
    sent(const PhoneCall.setTransition(crossfade: 4), 'setTransition', {'crossfade': 4.0});
    // Bit-perfect to a USB DAC, as Preferences chose (P7 step 9c).
    sent(const PhoneCall.setOutput(bitPerfect: true), 'setOutput', {'bitPerfect': true});
  });

  test("jackbird's own player's mixer and the phone's volume, as the plugin takes and gives them", () {
    sent(
      PhoneCall.mixer(id: BigInt.from(7), rate: 96000, channels: 2, samples: const ['24-bit', '32-bit', 'float']),
      'mixer',
      {
        'rate': 96000,
        'channels': 2,
        'samples': ['24-bit', '32-bit', 'float'],
      },
    );
    expect(
      phoneMixerOf({'taken': '24-bit', 'device': 'KA11', 'deviceId': 12, 'usb': true, 'offered': '24-bit/96.0'}),
      const PhoneMixer(taken: '24-bit', device: 'KA11', deviceId: 12, usb: true, offered: '24-bit/96.0'),
    );
    // No answer, or a failed one: through Android's mixer.
    const mixer = PhoneMixer(device: 'Android', deviceId: -1, usb: false, offered: '');
    expect(phoneMixerOf(null), mixer);
    expect(phoneMixerOf({'device': ''}), mixer);
    expect(phoneGainOf({'event': 'gain', 'gain': 0.25}), 0.25);
    expect(phoneGainOf({'event': 'gain', 'gain': 1}), 1.0);
    expect(phoneGainOf({'event': 'state', 'gain': 1}), isNull);
    expect(phoneGainOf('gain'), isNull);
  });

  test("the player's events, as PhonePlayer says them", () {
    expect(
      phoneEventOf({
        'event': 'state',
        'key': 'r:One',
        'playing': true,
        'playWhenReady': true,
        'position': 3,
        'duration': 200.5,
      }),
      const PhoneEvent.state(key: 'r:One', playing: true, position: 3, duration: 200.5),
    );
    // Nothing loaded yet: no key, no length.
    expect(
      phoneEventOf({'event': 'state', 'playing': false, 'playWhenReady': false, 'position': 0.0}),
      const PhoneEvent.state(playing: false, position: 0),
    );
    expect(
      phoneEventOf({'event': 'advance', 'key': 'r:Two', 'playing': true, 'position': 0.0}),
      const PhoneEvent.advance(key: 'r:Two'),
    );
    expect(phoneEventOf({'event': 'ended', 'key': 'r:Two'}), const PhoneEvent.ended(key: 'r:Two'));
    expect(
      phoneEventOf({'event': 'failed', 'key': 'r:Two', 'message': 'ERROR_CODE_IO_FILE_NOT_FOUND: gone'}),
      const PhoneEvent.failed(key: 'r:Two', message: 'ERROR_CODE_IO_FILE_NOT_FOUND: gone'),
    );
    expect(
      phoneEventOf({
        'event': 'sounding',
        'key': 'r:Two',
        'codec': 'FLAC',
        'format': {'rate': 96000, 'channels': 2, 'bits': 24},
        'route': {'device': 'Android', 'mode': 'shared', 'rate': 48000, 'sample': '', 'fidelity': 'mixer'},
        'offered': '',
      }),
      const PhoneEvent.sounding(
        key: 'r:Two',
        codec: 'FLAC',
        rate: 96000,
        bits: 24,
        route: PhoneRoute(device: 'Android', rate: 48000, fidelity: 'mixer'),
        offered: '',
      ),
    );
    // To a USB DAC, bit-perfect but for the phone's volume, and what the DAC takes; a way unsaid.
    expect(
      phoneEventOf({
        'event': 'sounding',
        'key': 'r:Two',
        'codec': 'FLAC',
        'format': {'rate': 96000, 'channels': 2, 'bits': 24},
        'route': {'device': 'USB DAC', 'mode': 'exclusive', 'rate': 96000, 'sample': 's24', 'fidelity': 'volume'},
        'offered': '16/24 bit · 44.1–192 kHz',
      }),
      const PhoneEvent.sounding(
        key: 'r:Two',
        codec: 'FLAC',
        rate: 96000,
        bits: 24,
        route: PhoneRoute(device: 'USB DAC', rate: 96000, fidelity: 'volume'),
        offered: '16/24 bit · 44.1–192 kHz',
      ),
    );
    expect(
      phoneEventOf({'event': 'sounding', 'key': 'r:Two', 'codec': 'MP3'}),
      const PhoneEvent.sounding(key: 'r:Two', codec: 'MP3', rate: 0, bits: 0, offered: ''),
    );
    expect(phoneEventOf({'event': 'insets'}), isNull);
    expect(phoneEventOf('nonsense'), isNull);
  });

  test("a phone's folder's calls and answers, as the plugin takes and gives them", () {
    final ask = FolderAsk(
      method: 'write',
      tree: 'content://t',
      path: 'A/x.json',
      to: '',
      data: Uint8List.fromList([1, 2]),
      write: false,
    );
    sent(PhoneCall.folder(id: BigInt.from(3), ask: ask), 'folder', {
      'method': 'write',
      'tree': 'content://t',
      'path': 'A/x.json',
      'to': '',
      'data': Uint8List.fromList([1, 2]),
      'write': false,
    });
    final walked = folderAnswerOf({
      'entries': [
        {'path': 'A/One.flac', 'name': 'One.flac', 'folder': false, 'size': 10, 'mtime': 1700000000000},
      ],
    });
    expect(walked.error, isNull);
    expect(walked.fd, -1);
    expect(walked.entries.single.path, 'A/One.flac');
    expect(walked.entries.single.mtime, BigInt.from(1700000000000));
    final opened = folderAnswerOf({'fd': 42});
    expect(opened.fd, 42);
    final read = folderAnswerOf({
      'data': Uint8List.fromList([7]),
    });
    expect(read.data, [7]);
    final missing = folderAnswerOf({'error': 'A/Two.flac', 'missing': true});
    expect((missing.error, missing.missing), ('A/Two.flac', true));
    expect(folderAnswerOf(null).error, 'no answer');
  });

  test("what the phone's player can do, as the plugin says it", () {
    expect(phoneOutputOf({'bitPerfect': true, 'usb': 'USB DAC'}), (possible: true, usb: 'USB DAC'));
    expect(phoneOutputOf({'bitPerfect': true, 'usb': null}), (possible: true, usb: null));
    expect(phoneOutputOf({'bitPerfect': false}), (possible: false, usb: null));
    expect(phoneOutputOf(null), (possible: false, usb: null), reason: 'no answer: it cannot');
  });

  test("the player's spectrum: asked at most every 25 ms, one call at a time, each answer given", () async {
    var now = Duration.zero;
    final answers = <Completer<Object?>>[];
    final given = <List<Object?>>[];
    final spectrum = PhoneSpectrum(
      ask: () => (answers..add(Completer())).last.future,
      give: (bins, rate) => given.add([bins?.toList(), rate]),
      now: () => now,
    );
    spectrum();
    expect(answers, hasLength(1));
    // On its way: not asked again, however long it takes.
    now += const Duration(milliseconds: 60);
    spectrum();
    expect(answers, hasLength(1));
    answers.last.complete({
      'bins': Uint8List.fromList([0, 128, 255]),
      'rate': 48000,
    });
    await pumpEventQueue();
    expect(given, [
      [
        [0, 128, 255],
        48000,
      ],
    ]);
    // Answered: asked again, as it was asked 60 ms ago.
    spectrum();
    expect(answers, hasLength(2));
    answers.last.complete({'bins': null});
    await pumpEventQueue();
    expect(given.last, [null, 0], reason: 'nothing heard');
    // Under 25 ms since: not yet.
    now += const Duration(milliseconds: 10);
    spectrum();
    expect(answers, hasLength(2));
    now += const Duration(milliseconds: 15);
    spectrum();
    expect(answers, hasLength(3));
    // A call that fails gives nothing, and the next is asked.
    answers.last.completeError(Exception('gone'));
    await pumpEventQueue();
    expect(given, hasLength(2));
    now += const Duration(milliseconds: 25);
    spectrum();
    expect(answers, hasLength(4));
  });
}
