// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'phone.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$PhoneCall {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PhoneCall);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'PhoneCall()';
}


}

/// @nodoc
class $PhoneCallCopyWith<$Res>  {
$PhoneCallCopyWith(PhoneCall _, $Res Function(PhoneCall) __);
}


/// Adds pattern-matching-related methods to [PhoneCall].
extension PhoneCallPatterns on PhoneCall {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( PhoneCall_SetQueue value)?  setQueue,TResult Function( PhoneCall_SetUpcoming value)?  setUpcoming,TResult Function( PhoneCall_Play value)?  play,TResult Function( PhoneCall_Pause value)?  pause,TResult Function( PhoneCall_Seek value)?  seek,TResult Function( PhoneCall_Stop value)?  stop,TResult Function( PhoneCall_SetTransition value)?  setTransition,TResult Function( PhoneCall_SetOutput value)?  setOutput,TResult Function( PhoneCall_Folder value)?  folder,TResult Function( PhoneCall_Mixer value)?  mixer,required TResult orElse(),}){
final _that = this;
switch (_that) {
case PhoneCall_SetQueue() when setQueue != null:
return setQueue(_that);case PhoneCall_SetUpcoming() when setUpcoming != null:
return setUpcoming(_that);case PhoneCall_Play() when play != null:
return play(_that);case PhoneCall_Pause() when pause != null:
return pause(_that);case PhoneCall_Seek() when seek != null:
return seek(_that);case PhoneCall_Stop() when stop != null:
return stop(_that);case PhoneCall_SetTransition() when setTransition != null:
return setTransition(_that);case PhoneCall_SetOutput() when setOutput != null:
return setOutput(_that);case PhoneCall_Folder() when folder != null:
return folder(_that);case PhoneCall_Mixer() when mixer != null:
return mixer(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( PhoneCall_SetQueue value)  setQueue,required TResult Function( PhoneCall_SetUpcoming value)  setUpcoming,required TResult Function( PhoneCall_Play value)  play,required TResult Function( PhoneCall_Pause value)  pause,required TResult Function( PhoneCall_Seek value)  seek,required TResult Function( PhoneCall_Stop value)  stop,required TResult Function( PhoneCall_SetTransition value)  setTransition,required TResult Function( PhoneCall_SetOutput value)  setOutput,required TResult Function( PhoneCall_Folder value)  folder,required TResult Function( PhoneCall_Mixer value)  mixer,}){
final _that = this;
switch (_that) {
case PhoneCall_SetQueue():
return setQueue(_that);case PhoneCall_SetUpcoming():
return setUpcoming(_that);case PhoneCall_Play():
return play(_that);case PhoneCall_Pause():
return pause(_that);case PhoneCall_Seek():
return seek(_that);case PhoneCall_Stop():
return stop(_that);case PhoneCall_SetTransition():
return setTransition(_that);case PhoneCall_SetOutput():
return setOutput(_that);case PhoneCall_Folder():
return folder(_that);case PhoneCall_Mixer():
return mixer(_that);}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( PhoneCall_SetQueue value)?  setQueue,TResult? Function( PhoneCall_SetUpcoming value)?  setUpcoming,TResult? Function( PhoneCall_Play value)?  play,TResult? Function( PhoneCall_Pause value)?  pause,TResult? Function( PhoneCall_Seek value)?  seek,TResult? Function( PhoneCall_Stop value)?  stop,TResult? Function( PhoneCall_SetTransition value)?  setTransition,TResult? Function( PhoneCall_SetOutput value)?  setOutput,TResult? Function( PhoneCall_Folder value)?  folder,TResult? Function( PhoneCall_Mixer value)?  mixer,}){
final _that = this;
switch (_that) {
case PhoneCall_SetQueue() when setQueue != null:
return setQueue(_that);case PhoneCall_SetUpcoming() when setUpcoming != null:
return setUpcoming(_that);case PhoneCall_Play() when play != null:
return play(_that);case PhoneCall_Pause() when pause != null:
return pause(_that);case PhoneCall_Seek() when seek != null:
return seek(_that);case PhoneCall_Stop() when stop != null:
return stop(_that);case PhoneCall_SetTransition() when setTransition != null:
return setTransition(_that);case PhoneCall_SetOutput() when setOutput != null:
return setOutput(_that);case PhoneCall_Folder() when folder != null:
return folder(_that);case PhoneCall_Mixer() when mixer != null:
return mixer(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function( List<PhoneSong> songs,  double at,  bool play)?  setQueue,TResult Function( List<PhoneSong> songs)?  setUpcoming,TResult Function()?  play,TResult Function()?  pause,TResult Function( double seconds)?  seek,TResult Function()?  stop,TResult Function( double crossfade)?  setTransition,TResult Function( bool bitPerfect)?  setOutput,TResult Function( BigInt id,  FolderAsk ask)?  folder,TResult Function( BigInt id,  int rate,  int channels,  List<String> samples)?  mixer,required TResult orElse(),}) {final _that = this;
switch (_that) {
case PhoneCall_SetQueue() when setQueue != null:
return setQueue(_that.songs,_that.at,_that.play);case PhoneCall_SetUpcoming() when setUpcoming != null:
return setUpcoming(_that.songs);case PhoneCall_Play() when play != null:
return play();case PhoneCall_Pause() when pause != null:
return pause();case PhoneCall_Seek() when seek != null:
return seek(_that.seconds);case PhoneCall_Stop() when stop != null:
return stop();case PhoneCall_SetTransition() when setTransition != null:
return setTransition(_that.crossfade);case PhoneCall_SetOutput() when setOutput != null:
return setOutput(_that.bitPerfect);case PhoneCall_Folder() when folder != null:
return folder(_that.id,_that.ask);case PhoneCall_Mixer() when mixer != null:
return mixer(_that.id,_that.rate,_that.channels,_that.samples);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function( List<PhoneSong> songs,  double at,  bool play)  setQueue,required TResult Function( List<PhoneSong> songs)  setUpcoming,required TResult Function()  play,required TResult Function()  pause,required TResult Function( double seconds)  seek,required TResult Function()  stop,required TResult Function( double crossfade)  setTransition,required TResult Function( bool bitPerfect)  setOutput,required TResult Function( BigInt id,  FolderAsk ask)  folder,required TResult Function( BigInt id,  int rate,  int channels,  List<String> samples)  mixer,}) {final _that = this;
switch (_that) {
case PhoneCall_SetQueue():
return setQueue(_that.songs,_that.at,_that.play);case PhoneCall_SetUpcoming():
return setUpcoming(_that.songs);case PhoneCall_Play():
return play();case PhoneCall_Pause():
return pause();case PhoneCall_Seek():
return seek(_that.seconds);case PhoneCall_Stop():
return stop();case PhoneCall_SetTransition():
return setTransition(_that.crossfade);case PhoneCall_SetOutput():
return setOutput(_that.bitPerfect);case PhoneCall_Folder():
return folder(_that.id,_that.ask);case PhoneCall_Mixer():
return mixer(_that.id,_that.rate,_that.channels,_that.samples);}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function( List<PhoneSong> songs,  double at,  bool play)?  setQueue,TResult? Function( List<PhoneSong> songs)?  setUpcoming,TResult? Function()?  play,TResult? Function()?  pause,TResult? Function( double seconds)?  seek,TResult? Function()?  stop,TResult? Function( double crossfade)?  setTransition,TResult? Function( bool bitPerfect)?  setOutput,TResult? Function( BigInt id,  FolderAsk ask)?  folder,TResult? Function( BigInt id,  int rate,  int channels,  List<String> samples)?  mixer,}) {final _that = this;
switch (_that) {
case PhoneCall_SetQueue() when setQueue != null:
return setQueue(_that.songs,_that.at,_that.play);case PhoneCall_SetUpcoming() when setUpcoming != null:
return setUpcoming(_that.songs);case PhoneCall_Play() when play != null:
return play();case PhoneCall_Pause() when pause != null:
return pause();case PhoneCall_Seek() when seek != null:
return seek(_that.seconds);case PhoneCall_Stop() when stop != null:
return stop();case PhoneCall_SetTransition() when setTransition != null:
return setTransition(_that.crossfade);case PhoneCall_SetOutput() when setOutput != null:
return setOutput(_that.bitPerfect);case PhoneCall_Folder() when folder != null:
return folder(_that.id,_that.ask);case PhoneCall_Mixer() when mixer != null:
return mixer(_that.id,_that.rate,_that.channels,_that.samples);case _:
  return null;

}
}

}

/// @nodoc


class PhoneCall_SetQueue extends PhoneCall {
  const PhoneCall_SetQueue({required  List<PhoneSong> songs, required this.at, required this.play}): _songs = songs,super._();
  

 final  List<PhoneSong> _songs;
 List<PhoneSong> get songs {
  if (_songs is EqualUnmodifiableListView) return _songs;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_songs);
}

 final  double at;
 final  bool play;

/// Create a copy of PhoneCall
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PhoneCall_SetQueueCopyWith<PhoneCall_SetQueue> get copyWith => _$PhoneCall_SetQueueCopyWithImpl<PhoneCall_SetQueue>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PhoneCall_SetQueue&&const DeepCollectionEquality().equals(other.songs, _songs)&&(identical(other.at, at) || other.at == at)&&(identical(other.play, play) || other.play == play));
}


@override
int get hashCode {
    return Object.hash(runtimeType,const DeepCollectionEquality().hash(_songs),at,play);
}

@override
String toString() {
    return 'PhoneCall.setQueue(songs: $songs, at: $at, play: $play)';
}


}

/// @nodoc
abstract mixin class $PhoneCall_SetQueueCopyWith<$Res> implements $PhoneCallCopyWith<$Res> {
  factory $PhoneCall_SetQueueCopyWith(PhoneCall_SetQueue value, $Res Function(PhoneCall_SetQueue) _then) = _$PhoneCall_SetQueueCopyWithImpl;
@useResult
$Res call({
 List<PhoneSong> songs, double at, bool play
});




}
/// @nodoc
class _$PhoneCall_SetQueueCopyWithImpl<$Res>
    implements $PhoneCall_SetQueueCopyWith<$Res> {
  _$PhoneCall_SetQueueCopyWithImpl(this._self, this._then);

  final PhoneCall_SetQueue _self;
  final $Res Function(PhoneCall_SetQueue) _then;

/// Create a copy of PhoneCall
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? songs = null,Object? at = null,Object? play = null,}) {
  return _then(PhoneCall_SetQueue(
songs: null == songs ? _self._songs : songs // ignore: cast_nullable_to_non_nullable
as List<PhoneSong>,at: null == at ? _self.at : at // ignore: cast_nullable_to_non_nullable
as double,play: null == play ? _self.play : play // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}


}

/// @nodoc


class PhoneCall_SetUpcoming extends PhoneCall {
  const PhoneCall_SetUpcoming({required  List<PhoneSong> songs}): _songs = songs,super._();
  

 final  List<PhoneSong> _songs;
 List<PhoneSong> get songs {
  if (_songs is EqualUnmodifiableListView) return _songs;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_songs);
}


/// Create a copy of PhoneCall
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PhoneCall_SetUpcomingCopyWith<PhoneCall_SetUpcoming> get copyWith => _$PhoneCall_SetUpcomingCopyWithImpl<PhoneCall_SetUpcoming>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PhoneCall_SetUpcoming&&const DeepCollectionEquality().equals(other.songs, _songs));
}


@override
int get hashCode {
    return Object.hash(runtimeType,const DeepCollectionEquality().hash(_songs));
}

@override
String toString() {
    return 'PhoneCall.setUpcoming(songs: $songs)';
}


}

/// @nodoc
abstract mixin class $PhoneCall_SetUpcomingCopyWith<$Res> implements $PhoneCallCopyWith<$Res> {
  factory $PhoneCall_SetUpcomingCopyWith(PhoneCall_SetUpcoming value, $Res Function(PhoneCall_SetUpcoming) _then) = _$PhoneCall_SetUpcomingCopyWithImpl;
@useResult
$Res call({
 List<PhoneSong> songs
});




}
/// @nodoc
class _$PhoneCall_SetUpcomingCopyWithImpl<$Res>
    implements $PhoneCall_SetUpcomingCopyWith<$Res> {
  _$PhoneCall_SetUpcomingCopyWithImpl(this._self, this._then);

  final PhoneCall_SetUpcoming _self;
  final $Res Function(PhoneCall_SetUpcoming) _then;

/// Create a copy of PhoneCall
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? songs = null,}) {
  return _then(PhoneCall_SetUpcoming(
songs: null == songs ? _self._songs : songs // ignore: cast_nullable_to_non_nullable
as List<PhoneSong>,
  ));
}


}

/// @nodoc


class PhoneCall_Play extends PhoneCall {
  const PhoneCall_Play(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PhoneCall_Play);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'PhoneCall.play()';
}


}




/// @nodoc


class PhoneCall_Pause extends PhoneCall {
  const PhoneCall_Pause(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PhoneCall_Pause);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'PhoneCall.pause()';
}


}




/// @nodoc


class PhoneCall_Seek extends PhoneCall {
  const PhoneCall_Seek({required this.seconds}): super._();
  

 final  double seconds;

/// Create a copy of PhoneCall
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PhoneCall_SeekCopyWith<PhoneCall_Seek> get copyWith => _$PhoneCall_SeekCopyWithImpl<PhoneCall_Seek>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PhoneCall_Seek&&(identical(other.seconds, seconds) || other.seconds == seconds));
}


@override
int get hashCode {
    return Object.hash(runtimeType,seconds);
}

@override
String toString() {
    return 'PhoneCall.seek(seconds: $seconds)';
}


}

/// @nodoc
abstract mixin class $PhoneCall_SeekCopyWith<$Res> implements $PhoneCallCopyWith<$Res> {
  factory $PhoneCall_SeekCopyWith(PhoneCall_Seek value, $Res Function(PhoneCall_Seek) _then) = _$PhoneCall_SeekCopyWithImpl;
@useResult
$Res call({
 double seconds
});




}
/// @nodoc
class _$PhoneCall_SeekCopyWithImpl<$Res>
    implements $PhoneCall_SeekCopyWith<$Res> {
  _$PhoneCall_SeekCopyWithImpl(this._self, this._then);

  final PhoneCall_Seek _self;
  final $Res Function(PhoneCall_Seek) _then;

/// Create a copy of PhoneCall
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? seconds = null,}) {
  return _then(PhoneCall_Seek(
seconds: null == seconds ? _self.seconds : seconds // ignore: cast_nullable_to_non_nullable
as double,
  ));
}


}

/// @nodoc


class PhoneCall_Stop extends PhoneCall {
  const PhoneCall_Stop(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PhoneCall_Stop);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'PhoneCall.stop()';
}


}




/// @nodoc


class PhoneCall_SetTransition extends PhoneCall {
  const PhoneCall_SetTransition({required this.crossfade}): super._();
  

 final  double crossfade;

/// Create a copy of PhoneCall
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PhoneCall_SetTransitionCopyWith<PhoneCall_SetTransition> get copyWith => _$PhoneCall_SetTransitionCopyWithImpl<PhoneCall_SetTransition>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PhoneCall_SetTransition&&(identical(other.crossfade, crossfade) || other.crossfade == crossfade));
}


@override
int get hashCode {
    return Object.hash(runtimeType,crossfade);
}

@override
String toString() {
    return 'PhoneCall.setTransition(crossfade: $crossfade)';
}


}

/// @nodoc
abstract mixin class $PhoneCall_SetTransitionCopyWith<$Res> implements $PhoneCallCopyWith<$Res> {
  factory $PhoneCall_SetTransitionCopyWith(PhoneCall_SetTransition value, $Res Function(PhoneCall_SetTransition) _then) = _$PhoneCall_SetTransitionCopyWithImpl;
@useResult
$Res call({
 double crossfade
});




}
/// @nodoc
class _$PhoneCall_SetTransitionCopyWithImpl<$Res>
    implements $PhoneCall_SetTransitionCopyWith<$Res> {
  _$PhoneCall_SetTransitionCopyWithImpl(this._self, this._then);

  final PhoneCall_SetTransition _self;
  final $Res Function(PhoneCall_SetTransition) _then;

/// Create a copy of PhoneCall
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? crossfade = null,}) {
  return _then(PhoneCall_SetTransition(
crossfade: null == crossfade ? _self.crossfade : crossfade // ignore: cast_nullable_to_non_nullable
as double,
  ));
}


}

/// @nodoc


class PhoneCall_SetOutput extends PhoneCall {
  const PhoneCall_SetOutput({required this.bitPerfect}): super._();
  

 final  bool bitPerfect;

/// Create a copy of PhoneCall
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PhoneCall_SetOutputCopyWith<PhoneCall_SetOutput> get copyWith => _$PhoneCall_SetOutputCopyWithImpl<PhoneCall_SetOutput>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PhoneCall_SetOutput&&(identical(other.bitPerfect, bitPerfect) || other.bitPerfect == bitPerfect));
}


@override
int get hashCode {
    return Object.hash(runtimeType,bitPerfect);
}

@override
String toString() {
    return 'PhoneCall.setOutput(bitPerfect: $bitPerfect)';
}


}

/// @nodoc
abstract mixin class $PhoneCall_SetOutputCopyWith<$Res> implements $PhoneCallCopyWith<$Res> {
  factory $PhoneCall_SetOutputCopyWith(PhoneCall_SetOutput value, $Res Function(PhoneCall_SetOutput) _then) = _$PhoneCall_SetOutputCopyWithImpl;
@useResult
$Res call({
 bool bitPerfect
});




}
/// @nodoc
class _$PhoneCall_SetOutputCopyWithImpl<$Res>
    implements $PhoneCall_SetOutputCopyWith<$Res> {
  _$PhoneCall_SetOutputCopyWithImpl(this._self, this._then);

  final PhoneCall_SetOutput _self;
  final $Res Function(PhoneCall_SetOutput) _then;

/// Create a copy of PhoneCall
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? bitPerfect = null,}) {
  return _then(PhoneCall_SetOutput(
bitPerfect: null == bitPerfect ? _self.bitPerfect : bitPerfect // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}


}

/// @nodoc


class PhoneCall_Folder extends PhoneCall {
  const PhoneCall_Folder({required this.id, required this.ask}): super._();
  

 final  BigInt id;
 final  FolderAsk ask;

/// Create a copy of PhoneCall
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PhoneCall_FolderCopyWith<PhoneCall_Folder> get copyWith => _$PhoneCall_FolderCopyWithImpl<PhoneCall_Folder>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PhoneCall_Folder&&(identical(other.id, id) || other.id == id)&&(identical(other.ask, ask) || other.ask == ask));
}


@override
int get hashCode {
    return Object.hash(runtimeType,id,ask);
}

@override
String toString() {
    return 'PhoneCall.folder(id: $id, ask: $ask)';
}


}

/// @nodoc
abstract mixin class $PhoneCall_FolderCopyWith<$Res> implements $PhoneCallCopyWith<$Res> {
  factory $PhoneCall_FolderCopyWith(PhoneCall_Folder value, $Res Function(PhoneCall_Folder) _then) = _$PhoneCall_FolderCopyWithImpl;
@useResult
$Res call({
 BigInt id, FolderAsk ask
});




}
/// @nodoc
class _$PhoneCall_FolderCopyWithImpl<$Res>
    implements $PhoneCall_FolderCopyWith<$Res> {
  _$PhoneCall_FolderCopyWithImpl(this._self, this._then);

  final PhoneCall_Folder _self;
  final $Res Function(PhoneCall_Folder) _then;

/// Create a copy of PhoneCall
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? id = null,Object? ask = null,}) {
  return _then(PhoneCall_Folder(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as BigInt,ask: null == ask ? _self.ask : ask // ignore: cast_nullable_to_non_nullable
as FolderAsk,
  ));
}


}

/// @nodoc


class PhoneCall_Mixer extends PhoneCall {
  const PhoneCall_Mixer({required this.id, required this.rate, required this.channels, required  List<String> samples}): _samples = samples,super._();
  

 final  BigInt id;
 final  int rate;
 final  int channels;
 final  List<String> _samples;
 List<String> get samples {
  if (_samples is EqualUnmodifiableListView) return _samples;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_samples);
}


/// Create a copy of PhoneCall
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PhoneCall_MixerCopyWith<PhoneCall_Mixer> get copyWith => _$PhoneCall_MixerCopyWithImpl<PhoneCall_Mixer>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PhoneCall_Mixer&&(identical(other.id, id) || other.id == id)&&(identical(other.rate, rate) || other.rate == rate)&&(identical(other.channels, channels) || other.channels == channels)&&const DeepCollectionEquality().equals(other.samples, _samples));
}


@override
int get hashCode {
    return Object.hash(runtimeType,id,rate,channels,const DeepCollectionEquality().hash(_samples));
}

@override
String toString() {
    return 'PhoneCall.mixer(id: $id, rate: $rate, channels: $channels, samples: $samples)';
}


}

/// @nodoc
abstract mixin class $PhoneCall_MixerCopyWith<$Res> implements $PhoneCallCopyWith<$Res> {
  factory $PhoneCall_MixerCopyWith(PhoneCall_Mixer value, $Res Function(PhoneCall_Mixer) _then) = _$PhoneCall_MixerCopyWithImpl;
@useResult
$Res call({
 BigInt id, int rate, int channels, List<String> samples
});




}
/// @nodoc
class _$PhoneCall_MixerCopyWithImpl<$Res>
    implements $PhoneCall_MixerCopyWith<$Res> {
  _$PhoneCall_MixerCopyWithImpl(this._self, this._then);

  final PhoneCall_Mixer _self;
  final $Res Function(PhoneCall_Mixer) _then;

/// Create a copy of PhoneCall
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? id = null,Object? rate = null,Object? channels = null,Object? samples = null,}) {
  return _then(PhoneCall_Mixer(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as BigInt,rate: null == rate ? _self.rate : rate // ignore: cast_nullable_to_non_nullable
as int,channels: null == channels ? _self.channels : channels // ignore: cast_nullable_to_non_nullable
as int,samples: null == samples ? _self._samples : samples // ignore: cast_nullable_to_non_nullable
as List<String>,
  ));
}


}

/// @nodoc
mixin _$PhoneEvent {

 String? get key;
/// Create a copy of PhoneEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PhoneEventCopyWith<PhoneEvent> get copyWith => _$PhoneEventCopyWithImpl<PhoneEvent>(this as PhoneEvent, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as PhoneEvent;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is PhoneEvent&&(identical(other.key, _this.key) || other.key == _this.key));
}


@override
int get hashCode {
  final _this = this as PhoneEvent;
  return Object.hash(runtimeType,_this.key);
}

@override
String toString() {
  final _this = this as PhoneEvent;
  return 'PhoneEvent(key: ${_this.key})';
}


}

/// @nodoc
abstract mixin class $PhoneEventCopyWith<$Res>  {
  factory $PhoneEventCopyWith(PhoneEvent value, $Res Function(PhoneEvent) _then) = _$PhoneEventCopyWithImpl;
@useResult
$Res call({
 String key
});




}
/// @nodoc
class _$PhoneEventCopyWithImpl<$Res>
    implements $PhoneEventCopyWith<$Res> {
  _$PhoneEventCopyWithImpl(this._self, this._then);

  final PhoneEvent _self;
  final $Res Function(PhoneEvent) _then;

/// Create a copy of PhoneEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? key = null,}) {
  return _then(_self.copyWith(
key: null == key ? _self.key! : key // ignore: cast_nullable_to_non_nullable
as String,
  ));
}

}


/// Adds pattern-matching-related methods to [PhoneEvent].
extension PhoneEventPatterns on PhoneEvent {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( PhoneEvent_State value)?  state,TResult Function( PhoneEvent_Advance value)?  advance,TResult Function( PhoneEvent_Ended value)?  ended,TResult Function( PhoneEvent_Failed value)?  failed,TResult Function( PhoneEvent_Sounding value)?  sounding,required TResult orElse(),}){
final _that = this;
switch (_that) {
case PhoneEvent_State() when state != null:
return state(_that);case PhoneEvent_Advance() when advance != null:
return advance(_that);case PhoneEvent_Ended() when ended != null:
return ended(_that);case PhoneEvent_Failed() when failed != null:
return failed(_that);case PhoneEvent_Sounding() when sounding != null:
return sounding(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( PhoneEvent_State value)  state,required TResult Function( PhoneEvent_Advance value)  advance,required TResult Function( PhoneEvent_Ended value)  ended,required TResult Function( PhoneEvent_Failed value)  failed,required TResult Function( PhoneEvent_Sounding value)  sounding,}){
final _that = this;
switch (_that) {
case PhoneEvent_State():
return state(_that);case PhoneEvent_Advance():
return advance(_that);case PhoneEvent_Ended():
return ended(_that);case PhoneEvent_Failed():
return failed(_that);case PhoneEvent_Sounding():
return sounding(_that);}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( PhoneEvent_State value)?  state,TResult? Function( PhoneEvent_Advance value)?  advance,TResult? Function( PhoneEvent_Ended value)?  ended,TResult? Function( PhoneEvent_Failed value)?  failed,TResult? Function( PhoneEvent_Sounding value)?  sounding,}){
final _that = this;
switch (_that) {
case PhoneEvent_State() when state != null:
return state(_that);case PhoneEvent_Advance() when advance != null:
return advance(_that);case PhoneEvent_Ended() when ended != null:
return ended(_that);case PhoneEvent_Failed() when failed != null:
return failed(_that);case PhoneEvent_Sounding() when sounding != null:
return sounding(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function( String? key,  bool playing,  double position,  double? duration)?  state,TResult Function( String? key)?  advance,TResult Function( String? key)?  ended,TResult Function( String? key,  String message)?  failed,TResult Function( String key,  String codec,  int rate,  int bits,  PhoneRoute? route,  String offered)?  sounding,required TResult orElse(),}) {final _that = this;
switch (_that) {
case PhoneEvent_State() when state != null:
return state(_that.key,_that.playing,_that.position,_that.duration);case PhoneEvent_Advance() when advance != null:
return advance(_that.key);case PhoneEvent_Ended() when ended != null:
return ended(_that.key);case PhoneEvent_Failed() when failed != null:
return failed(_that.key,_that.message);case PhoneEvent_Sounding() when sounding != null:
return sounding(_that.key,_that.codec,_that.rate,_that.bits,_that.route,_that.offered);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function( String? key,  bool playing,  double position,  double? duration)  state,required TResult Function( String? key)  advance,required TResult Function( String? key)  ended,required TResult Function( String? key,  String message)  failed,required TResult Function( String key,  String codec,  int rate,  int bits,  PhoneRoute? route,  String offered)  sounding,}) {final _that = this;
switch (_that) {
case PhoneEvent_State():
return state(_that.key,_that.playing,_that.position,_that.duration);case PhoneEvent_Advance():
return advance(_that.key);case PhoneEvent_Ended():
return ended(_that.key);case PhoneEvent_Failed():
return failed(_that.key,_that.message);case PhoneEvent_Sounding():
return sounding(_that.key,_that.codec,_that.rate,_that.bits,_that.route,_that.offered);}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function( String? key,  bool playing,  double position,  double? duration)?  state,TResult? Function( String? key)?  advance,TResult? Function( String? key)?  ended,TResult? Function( String? key,  String message)?  failed,TResult? Function( String key,  String codec,  int rate,  int bits,  PhoneRoute? route,  String offered)?  sounding,}) {final _that = this;
switch (_that) {
case PhoneEvent_State() when state != null:
return state(_that.key,_that.playing,_that.position,_that.duration);case PhoneEvent_Advance() when advance != null:
return advance(_that.key);case PhoneEvent_Ended() when ended != null:
return ended(_that.key);case PhoneEvent_Failed() when failed != null:
return failed(_that.key,_that.message);case PhoneEvent_Sounding() when sounding != null:
return sounding(_that.key,_that.codec,_that.rate,_that.bits,_that.route,_that.offered);case _:
  return null;

}
}

}

/// @nodoc


class PhoneEvent_State extends PhoneEvent {
  const PhoneEvent_State({this.key, required this.playing, required this.position, this.duration}): super._();
  

@override final  String? key;
 final  bool playing;
 final  double position;
 final  double? duration;

/// Create a copy of PhoneEvent
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PhoneEvent_StateCopyWith<PhoneEvent_State> get copyWith => _$PhoneEvent_StateCopyWithImpl<PhoneEvent_State>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PhoneEvent_State&&(identical(other.key, key) || other.key == key)&&(identical(other.playing, playing) || other.playing == playing)&&(identical(other.position, position) || other.position == position)&&(identical(other.duration, duration) || other.duration == duration));
}


@override
int get hashCode {
    return Object.hash(runtimeType,key,playing,position,duration);
}

@override
String toString() {
    return 'PhoneEvent.state(key: $key, playing: $playing, position: $position, duration: $duration)';
}


}

/// @nodoc
abstract mixin class $PhoneEvent_StateCopyWith<$Res> implements $PhoneEventCopyWith<$Res> {
  factory $PhoneEvent_StateCopyWith(PhoneEvent_State value, $Res Function(PhoneEvent_State) _then) = _$PhoneEvent_StateCopyWithImpl;
@override @useResult
$Res call({
 String? key, bool playing, double position, double? duration
});




}
/// @nodoc
class _$PhoneEvent_StateCopyWithImpl<$Res>
    implements $PhoneEvent_StateCopyWith<$Res> {
  _$PhoneEvent_StateCopyWithImpl(this._self, this._then);

  final PhoneEvent_State _self;
  final $Res Function(PhoneEvent_State) _then;

/// Create a copy of PhoneEvent
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? key = freezed,Object? playing = null,Object? position = null,Object? duration = freezed,}) {
  return _then(PhoneEvent_State(
key: freezed == key ? _self.key : key // ignore: cast_nullable_to_non_nullable
as String?,playing: null == playing ? _self.playing : playing // ignore: cast_nullable_to_non_nullable
as bool,position: null == position ? _self.position : position // ignore: cast_nullable_to_non_nullable
as double,duration: freezed == duration ? _self.duration : duration // ignore: cast_nullable_to_non_nullable
as double?,
  ));
}


}

/// @nodoc


class PhoneEvent_Advance extends PhoneEvent {
  const PhoneEvent_Advance({this.key}): super._();
  

@override final  String? key;

/// Create a copy of PhoneEvent
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PhoneEvent_AdvanceCopyWith<PhoneEvent_Advance> get copyWith => _$PhoneEvent_AdvanceCopyWithImpl<PhoneEvent_Advance>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PhoneEvent_Advance&&(identical(other.key, key) || other.key == key));
}


@override
int get hashCode {
    return Object.hash(runtimeType,key);
}

@override
String toString() {
    return 'PhoneEvent.advance(key: $key)';
}


}

/// @nodoc
abstract mixin class $PhoneEvent_AdvanceCopyWith<$Res> implements $PhoneEventCopyWith<$Res> {
  factory $PhoneEvent_AdvanceCopyWith(PhoneEvent_Advance value, $Res Function(PhoneEvent_Advance) _then) = _$PhoneEvent_AdvanceCopyWithImpl;
@override @useResult
$Res call({
 String? key
});




}
/// @nodoc
class _$PhoneEvent_AdvanceCopyWithImpl<$Res>
    implements $PhoneEvent_AdvanceCopyWith<$Res> {
  _$PhoneEvent_AdvanceCopyWithImpl(this._self, this._then);

  final PhoneEvent_Advance _self;
  final $Res Function(PhoneEvent_Advance) _then;

/// Create a copy of PhoneEvent
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? key = freezed,}) {
  return _then(PhoneEvent_Advance(
key: freezed == key ? _self.key : key // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}


}

/// @nodoc


class PhoneEvent_Ended extends PhoneEvent {
  const PhoneEvent_Ended({this.key}): super._();
  

@override final  String? key;

/// Create a copy of PhoneEvent
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PhoneEvent_EndedCopyWith<PhoneEvent_Ended> get copyWith => _$PhoneEvent_EndedCopyWithImpl<PhoneEvent_Ended>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PhoneEvent_Ended&&(identical(other.key, key) || other.key == key));
}


@override
int get hashCode {
    return Object.hash(runtimeType,key);
}

@override
String toString() {
    return 'PhoneEvent.ended(key: $key)';
}


}

/// @nodoc
abstract mixin class $PhoneEvent_EndedCopyWith<$Res> implements $PhoneEventCopyWith<$Res> {
  factory $PhoneEvent_EndedCopyWith(PhoneEvent_Ended value, $Res Function(PhoneEvent_Ended) _then) = _$PhoneEvent_EndedCopyWithImpl;
@override @useResult
$Res call({
 String? key
});




}
/// @nodoc
class _$PhoneEvent_EndedCopyWithImpl<$Res>
    implements $PhoneEvent_EndedCopyWith<$Res> {
  _$PhoneEvent_EndedCopyWithImpl(this._self, this._then);

  final PhoneEvent_Ended _self;
  final $Res Function(PhoneEvent_Ended) _then;

/// Create a copy of PhoneEvent
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? key = freezed,}) {
  return _then(PhoneEvent_Ended(
key: freezed == key ? _self.key : key // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}


}

/// @nodoc


class PhoneEvent_Failed extends PhoneEvent {
  const PhoneEvent_Failed({this.key, required this.message}): super._();
  

@override final  String? key;
 final  String message;

/// Create a copy of PhoneEvent
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PhoneEvent_FailedCopyWith<PhoneEvent_Failed> get copyWith => _$PhoneEvent_FailedCopyWithImpl<PhoneEvent_Failed>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PhoneEvent_Failed&&(identical(other.key, key) || other.key == key)&&(identical(other.message, message) || other.message == message));
}


@override
int get hashCode {
    return Object.hash(runtimeType,key,message);
}

@override
String toString() {
    return 'PhoneEvent.failed(key: $key, message: $message)';
}


}

/// @nodoc
abstract mixin class $PhoneEvent_FailedCopyWith<$Res> implements $PhoneEventCopyWith<$Res> {
  factory $PhoneEvent_FailedCopyWith(PhoneEvent_Failed value, $Res Function(PhoneEvent_Failed) _then) = _$PhoneEvent_FailedCopyWithImpl;
@override @useResult
$Res call({
 String? key, String message
});




}
/// @nodoc
class _$PhoneEvent_FailedCopyWithImpl<$Res>
    implements $PhoneEvent_FailedCopyWith<$Res> {
  _$PhoneEvent_FailedCopyWithImpl(this._self, this._then);

  final PhoneEvent_Failed _self;
  final $Res Function(PhoneEvent_Failed) _then;

/// Create a copy of PhoneEvent
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? key = freezed,Object? message = null,}) {
  return _then(PhoneEvent_Failed(
key: freezed == key ? _self.key : key // ignore: cast_nullable_to_non_nullable
as String?,message: null == message ? _self.message : message // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class PhoneEvent_Sounding extends PhoneEvent {
  const PhoneEvent_Sounding({required this.key, required this.codec, required this.rate, required this.bits, this.route, required this.offered}): super._();
  

@override final  String key;
 final  String codec;
 final  int rate;
 final  int bits;
 final  PhoneRoute? route;
 final  String offered;

/// Create a copy of PhoneEvent
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PhoneEvent_SoundingCopyWith<PhoneEvent_Sounding> get copyWith => _$PhoneEvent_SoundingCopyWithImpl<PhoneEvent_Sounding>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is PhoneEvent_Sounding&&(identical(other.key, key) || other.key == key)&&(identical(other.codec, codec) || other.codec == codec)&&(identical(other.rate, rate) || other.rate == rate)&&(identical(other.bits, bits) || other.bits == bits)&&(identical(other.route, route) || other.route == route)&&(identical(other.offered, offered) || other.offered == offered));
}


@override
int get hashCode {
    return Object.hash(runtimeType,key,codec,rate,bits,route,offered);
}

@override
String toString() {
    return 'PhoneEvent.sounding(key: $key, codec: $codec, rate: $rate, bits: $bits, route: $route, offered: $offered)';
}


}

/// @nodoc
abstract mixin class $PhoneEvent_SoundingCopyWith<$Res> implements $PhoneEventCopyWith<$Res> {
  factory $PhoneEvent_SoundingCopyWith(PhoneEvent_Sounding value, $Res Function(PhoneEvent_Sounding) _then) = _$PhoneEvent_SoundingCopyWithImpl;
@override @useResult
$Res call({
 String key, String codec, int rate, int bits, PhoneRoute? route, String offered
});




}
/// @nodoc
class _$PhoneEvent_SoundingCopyWithImpl<$Res>
    implements $PhoneEvent_SoundingCopyWith<$Res> {
  _$PhoneEvent_SoundingCopyWithImpl(this._self, this._then);

  final PhoneEvent_Sounding _self;
  final $Res Function(PhoneEvent_Sounding) _then;

/// Create a copy of PhoneEvent
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? key = null,Object? codec = null,Object? rate = null,Object? bits = null,Object? route = freezed,Object? offered = null,}) {
  return _then(PhoneEvent_Sounding(
key: null == key ? _self.key : key // ignore: cast_nullable_to_non_nullable
as String,codec: null == codec ? _self.codec : codec // ignore: cast_nullable_to_non_nullable
as String,rate: null == rate ? _self.rate : rate // ignore: cast_nullable_to_non_nullable
as int,bits: null == bits ? _self.bits : bits // ignore: cast_nullable_to_non_nullable
as int,route: freezed == route ? _self.route : route // ignore: cast_nullable_to_non_nullable
as PhoneRoute?,offered: null == offered ? _self.offered : offered // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

// dart format on
