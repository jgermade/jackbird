// The phone's player's calls and events as the plugin's channel carries them (lib/engine/phone.dart;
// P6 step 6). No engine runs: the generated classes are plain Dart.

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
    const song = PhoneSong(key: 'r:A/One.flac', url: '/data/songs/One.flac', title: 'One');
    sent(const PhoneCall.setQueue(songs: [song], at: 12, play: true), 'setQueue', {
      'songs': [
        {'key': 'r:A/One.flac', 'url': '/data/songs/One.flac', 'title': 'One'},
      ],
      'at': 12.0,
      'play': true,
    });
    sent(const PhoneCall.setUpcoming(songs: []), 'setUpcoming', {'songs': <Object>[]});
    sent(const PhoneCall.play(), 'play', null);
    sent(const PhoneCall.pause(), 'pause', null);
    sent(const PhoneCall.seek(seconds: 5), 'seek', {'seconds': 5.0});
    sent(const PhoneCall.stop(), 'stop', null);
    sent(const PhoneCall.setTransition(crossfade: 4), 'setTransition', {'crossfade': 4.0});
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
        'route': {'device': 'Android', 'mode': 'shared'},
        'offered': '',
      }),
      const PhoneEvent.sounding(key: 'r:Two', codec: 'FLAC', rate: 96000, bits: 24),
    );
    expect(phoneEventOf({'event': 'insets'}), isNull);
    expect(phoneEventOf('nonsense'), isNull);
  });
}
