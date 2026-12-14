// The phone's check (P7 step 9b, lib/phone_check.dart): what a build is made to check, and the
// songs it plays. The check itself runs in Android's emulator (mobile.yml, scripts/phone-check.mjs).

import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:jackbird/phone_check.dart';

import 'library_fixtures.dart';

void main() {
  test('what a build is made to check: none unless it says, the JSON mobile.yml gives', () {
    expect(phoneCheck, isNull, reason: 'the tests are not built for it');
    expect(PhoneCheck.parse(''), isNull);
    expect(PhoneCheck.parse('not json'), isNull);
    expect(PhoneCheck.parse('{"address":"http://10.0.2.2:4647"}'), isNull, reason: 'the folder and report missing');
    final check = PhoneCheck.parse(
      '{"address":"http://10.0.2.2:4647","folder":"/tmp/jackbird-phone-music","report":"http://10.0.2.2:4700/report",'
      '"deviceFolder":"content://com.android.externalstorage.documents/document/primary%3AMusic%2Fjackbird-check"}',
    )!;
    expect(check.address, 'http://10.0.2.2:4647');
    expect(check.folder, '/tmp/jackbird-phone-music');
    expect(check.report, 'http://10.0.2.2:4700/report');
    expect(check.deviceFolder, startsWith('content://'));
    expect(
      PhoneCheck.parse('{"address":"a","folder":"b","report":"c"}')!.deviceFolder,
      isNull,
      reason: 'no folder of the phone: iOS',
    );
  });

  test('the phone\'s measure, asked by the launch intent\'s check: its JSON in base64', () {
    String asked(String json) => base64Encode(utf8.encode(json));
    expect(PhoneCheck.measureAsked(null), isFalse);
    expect(PhoneCheck.measureAsked(''), isFalse);
    expect(PhoneCheck.measureAsked('not base64'), isFalse);
    expect(PhoneCheck.measureAsked(asked('{"measure":true}')), isTrue);
    expect(PhoneCheck.measureAsked(asked('{"measure":false}')), isFalse);
    expect(PhoneCheck.measureAsked(asked('{"address":"a","folder":"b","report":"c"}')), isFalse);
    expect(PhoneCheck.asked(asked('{"measure":true}')), isNull, reason: 'a measure is no check');
  });

  test('the FLAC played: the first by its path that is not a silence', () {
    final tracks = [
      song('silence-20s.flac', 'Silence', 1),
      song('mp3-44.mp3', 'An MP3', 1),
      song('flac-24-96.flac', 'Later', 1),
      song('flac-16-44.flac', 'First', 1),
    ];
    expect(flacOf(tracks)?.relativePath, 'flac-16-44.flac');
    expect(flacOf([song('silence-20s.flac', 'Silence', 1)]), isNull);
  });

  test("the background's queue: the silence and its copies, in order", () {
    final tracks = [
      song('silence-20s-3.flac', 'Three', 1),
      song('flac-16-44.flac', 'A FLAC', 1),
      song('silence-20s.flac', 'One', 1),
      song('silence-20s-2.flac', 'Two', 1),
      song('old/silence-20s.flac.txt', 'Not a song', 1),
      song('silence-20s-b.flac', 'Not a copy', 1),
    ];
    expect(
      [for (final track in silencesOf(tracks)) track.relativePath],
      ['silence-20s-2.flac', 'silence-20s-3.flac', 'silence-20s.flac'],
    );
  });
}
