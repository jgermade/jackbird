// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'library_wire.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$MenuAct {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is MenuAct);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'MenuAct()';
}


}

/// @nodoc
class $MenuActCopyWith<$Res>  {
$MenuActCopyWith(MenuAct _, $Res Function(MenuAct) __);
}


/// Adds pattern-matching-related methods to [MenuAct].
extension MenuActPatterns on MenuAct {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( MenuAct_Pane value)?  pane,TResult Function( MenuAct_Revealed value)?  revealed,TResult Function( MenuAct_CopyAsked value)?  copyAsked,TResult Function( MenuAct_Favourite value)?  favourite,TResult Function( MenuAct_SendToIpod value)?  sendToIpod,TResult Function( MenuAct_RemoveFromIpod value)?  removeFromIpod,TResult Function( MenuAct_ArtistPicture value)?  artistPicture,required TResult orElse(),}){
final _that = this;
switch (_that) {
case MenuAct_Pane() when pane != null:
return pane(_that);case MenuAct_Revealed() when revealed != null:
return revealed(_that);case MenuAct_CopyAsked() when copyAsked != null:
return copyAsked(_that);case MenuAct_Favourite() when favourite != null:
return favourite(_that);case MenuAct_SendToIpod() when sendToIpod != null:
return sendToIpod(_that);case MenuAct_RemoveFromIpod() when removeFromIpod != null:
return removeFromIpod(_that);case MenuAct_ArtistPicture() when artistPicture != null:
return artistPicture(_that);case _:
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

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( MenuAct_Pane value)  pane,required TResult Function( MenuAct_Revealed value)  revealed,required TResult Function( MenuAct_CopyAsked value)  copyAsked,required TResult Function( MenuAct_Favourite value)  favourite,required TResult Function( MenuAct_SendToIpod value)  sendToIpod,required TResult Function( MenuAct_RemoveFromIpod value)  removeFromIpod,required TResult Function( MenuAct_ArtistPicture value)  artistPicture,}){
final _that = this;
switch (_that) {
case MenuAct_Pane():
return pane(_that);case MenuAct_Revealed():
return revealed(_that);case MenuAct_CopyAsked():
return copyAsked(_that);case MenuAct_Favourite():
return favourite(_that);case MenuAct_SendToIpod():
return sendToIpod(_that);case MenuAct_RemoveFromIpod():
return removeFromIpod(_that);case MenuAct_ArtistPicture():
return artistPicture(_that);}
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( MenuAct_Pane value)?  pane,TResult? Function( MenuAct_Revealed value)?  revealed,TResult? Function( MenuAct_CopyAsked value)?  copyAsked,TResult? Function( MenuAct_Favourite value)?  favourite,TResult? Function( MenuAct_SendToIpod value)?  sendToIpod,TResult? Function( MenuAct_RemoveFromIpod value)?  removeFromIpod,TResult? Function( MenuAct_ArtistPicture value)?  artistPicture,}){
final _that = this;
switch (_that) {
case MenuAct_Pane() when pane != null:
return pane(_that);case MenuAct_Revealed() when revealed != null:
return revealed(_that);case MenuAct_CopyAsked() when copyAsked != null:
return copyAsked(_that);case MenuAct_Favourite() when favourite != null:
return favourite(_that);case MenuAct_SendToIpod() when sendToIpod != null:
return sendToIpod(_that);case MenuAct_RemoveFromIpod() when removeFromIpod != null:
return removeFromIpod(_that);case MenuAct_ArtistPicture() when artistPicture != null:
return artistPicture(_that);case _:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function( Pane pane)?  pane,TResult Function( String root,  String track)?  revealed,TResult Function()?  copyAsked,TResult Function( String path)?  favourite,TResult Function( String root,  List<String> tracks)?  sendToIpod,TResult Function( String root,  List<String> tracks)?  removeFromIpod,TResult Function( String artist)?  artistPicture,required TResult orElse(),}) {final _that = this;
switch (_that) {
case MenuAct_Pane() when pane != null:
return pane(_that.pane);case MenuAct_Revealed() when revealed != null:
return revealed(_that.root,_that.track);case MenuAct_CopyAsked() when copyAsked != null:
return copyAsked();case MenuAct_Favourite() when favourite != null:
return favourite(_that.path);case MenuAct_SendToIpod() when sendToIpod != null:
return sendToIpod(_that.root,_that.tracks);case MenuAct_RemoveFromIpod() when removeFromIpod != null:
return removeFromIpod(_that.root,_that.tracks);case MenuAct_ArtistPicture() when artistPicture != null:
return artistPicture(_that.artist);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function( Pane pane)  pane,required TResult Function( String root,  String track)  revealed,required TResult Function()  copyAsked,required TResult Function( String path)  favourite,required TResult Function( String root,  List<String> tracks)  sendToIpod,required TResult Function( String root,  List<String> tracks)  removeFromIpod,required TResult Function( String artist)  artistPicture,}) {final _that = this;
switch (_that) {
case MenuAct_Pane():
return pane(_that.pane);case MenuAct_Revealed():
return revealed(_that.root,_that.track);case MenuAct_CopyAsked():
return copyAsked();case MenuAct_Favourite():
return favourite(_that.path);case MenuAct_SendToIpod():
return sendToIpod(_that.root,_that.tracks);case MenuAct_RemoveFromIpod():
return removeFromIpod(_that.root,_that.tracks);case MenuAct_ArtistPicture():
return artistPicture(_that.artist);}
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function( Pane pane)?  pane,TResult? Function( String root,  String track)?  revealed,TResult? Function()?  copyAsked,TResult? Function( String path)?  favourite,TResult? Function( String root,  List<String> tracks)?  sendToIpod,TResult? Function( String root,  List<String> tracks)?  removeFromIpod,TResult? Function( String artist)?  artistPicture,}) {final _that = this;
switch (_that) {
case MenuAct_Pane() when pane != null:
return pane(_that.pane);case MenuAct_Revealed() when revealed != null:
return revealed(_that.root,_that.track);case MenuAct_CopyAsked() when copyAsked != null:
return copyAsked();case MenuAct_Favourite() when favourite != null:
return favourite(_that.path);case MenuAct_SendToIpod() when sendToIpod != null:
return sendToIpod(_that.root,_that.tracks);case MenuAct_RemoveFromIpod() when removeFromIpod != null:
return removeFromIpod(_that.root,_that.tracks);case MenuAct_ArtistPicture() when artistPicture != null:
return artistPicture(_that.artist);case _:
  return null;

}
}

}

/// @nodoc


class MenuAct_Pane extends MenuAct {
  const MenuAct_Pane({required this.pane}): super._();
  

/// Which.
 final  Pane pane;

/// Create a copy of MenuAct
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$MenuAct_PaneCopyWith<MenuAct_Pane> get copyWith => _$MenuAct_PaneCopyWithImpl<MenuAct_Pane>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is MenuAct_Pane&&(identical(other.pane, pane) || other.pane == pane));
}


@override
int get hashCode {
    return Object.hash(runtimeType,pane);
}

@override
String toString() {
    return 'MenuAct.pane(pane: $pane)';
}


}

/// @nodoc
abstract mixin class $MenuAct_PaneCopyWith<$Res> implements $MenuActCopyWith<$Res> {
  factory $MenuAct_PaneCopyWith(MenuAct_Pane value, $Res Function(MenuAct_Pane) _then) = _$MenuAct_PaneCopyWithImpl;
@useResult
$Res call({
 Pane pane
});




}
/// @nodoc
class _$MenuAct_PaneCopyWithImpl<$Res>
    implements $MenuAct_PaneCopyWith<$Res> {
  _$MenuAct_PaneCopyWithImpl(this._self, this._then);

  final MenuAct_Pane _self;
  final $Res Function(MenuAct_Pane) _then;

/// Create a copy of MenuAct
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? pane = null,}) {
  return _then(MenuAct_Pane(
pane: null == pane ? _self.pane : pane // ignore: cast_nullable_to_non_nullable
as Pane,
  ));
}


}

/// @nodoc


class MenuAct_Revealed extends MenuAct {
  const MenuAct_Revealed({required this.root, required this.track}): super._();
  

/// Its root.
 final  String root;
/// The track.
 final  String track;

/// Create a copy of MenuAct
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$MenuAct_RevealedCopyWith<MenuAct_Revealed> get copyWith => _$MenuAct_RevealedCopyWithImpl<MenuAct_Revealed>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is MenuAct_Revealed&&(identical(other.root, root) || other.root == root)&&(identical(other.track, track) || other.track == track));
}


@override
int get hashCode {
    return Object.hash(runtimeType,root,track);
}

@override
String toString() {
    return 'MenuAct.revealed(root: $root, track: $track)';
}


}

/// @nodoc
abstract mixin class $MenuAct_RevealedCopyWith<$Res> implements $MenuActCopyWith<$Res> {
  factory $MenuAct_RevealedCopyWith(MenuAct_Revealed value, $Res Function(MenuAct_Revealed) _then) = _$MenuAct_RevealedCopyWithImpl;
@useResult
$Res call({
 String root, String track
});




}
/// @nodoc
class _$MenuAct_RevealedCopyWithImpl<$Res>
    implements $MenuAct_RevealedCopyWith<$Res> {
  _$MenuAct_RevealedCopyWithImpl(this._self, this._then);

  final MenuAct_Revealed _self;
  final $Res Function(MenuAct_Revealed) _then;

/// Create a copy of MenuAct
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? root = null,Object? track = null,}) {
  return _then(MenuAct_Revealed(
root: null == root ? _self.root : root // ignore: cast_nullable_to_non_nullable
as String,track: null == track ? _self.track : track // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class MenuAct_CopyAsked extends MenuAct {
  const MenuAct_CopyAsked(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is MenuAct_CopyAsked);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'MenuAct.copyAsked()';
}


}




/// @nodoc


class MenuAct_Favourite extends MenuAct {
  const MenuAct_Favourite({required this.path}): super._();
  

/// Its path.
 final  String path;

/// Create a copy of MenuAct
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$MenuAct_FavouriteCopyWith<MenuAct_Favourite> get copyWith => _$MenuAct_FavouriteCopyWithImpl<MenuAct_Favourite>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is MenuAct_Favourite&&(identical(other.path, path) || other.path == path));
}


@override
int get hashCode {
    return Object.hash(runtimeType,path);
}

@override
String toString() {
    return 'MenuAct.favourite(path: $path)';
}


}

/// @nodoc
abstract mixin class $MenuAct_FavouriteCopyWith<$Res> implements $MenuActCopyWith<$Res> {
  factory $MenuAct_FavouriteCopyWith(MenuAct_Favourite value, $Res Function(MenuAct_Favourite) _then) = _$MenuAct_FavouriteCopyWithImpl;
@useResult
$Res call({
 String path
});




}
/// @nodoc
class _$MenuAct_FavouriteCopyWithImpl<$Res>
    implements $MenuAct_FavouriteCopyWith<$Res> {
  _$MenuAct_FavouriteCopyWithImpl(this._self, this._then);

  final MenuAct_Favourite _self;
  final $Res Function(MenuAct_Favourite) _then;

/// Create a copy of MenuAct
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? path = null,}) {
  return _then(MenuAct_Favourite(
path: null == path ? _self.path : path // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class MenuAct_SendToIpod extends MenuAct {
  const MenuAct_SendToIpod({required this.root, required  List<String> tracks}): _tracks = tracks,super._();
  

/// Their root.
 final  String root;
/// The songs.
 final  List<String> _tracks;
/// The songs.
 List<String> get tracks {
  if (_tracks is EqualUnmodifiableListView) return _tracks;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_tracks);
}


/// Create a copy of MenuAct
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$MenuAct_SendToIpodCopyWith<MenuAct_SendToIpod> get copyWith => _$MenuAct_SendToIpodCopyWithImpl<MenuAct_SendToIpod>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is MenuAct_SendToIpod&&(identical(other.root, root) || other.root == root)&&const DeepCollectionEquality().equals(other.tracks, _tracks));
}


@override
int get hashCode {
    return Object.hash(runtimeType,root,const DeepCollectionEquality().hash(_tracks));
}

@override
String toString() {
    return 'MenuAct.sendToIpod(root: $root, tracks: $tracks)';
}


}

/// @nodoc
abstract mixin class $MenuAct_SendToIpodCopyWith<$Res> implements $MenuActCopyWith<$Res> {
  factory $MenuAct_SendToIpodCopyWith(MenuAct_SendToIpod value, $Res Function(MenuAct_SendToIpod) _then) = _$MenuAct_SendToIpodCopyWithImpl;
@useResult
$Res call({
 String root, List<String> tracks
});




}
/// @nodoc
class _$MenuAct_SendToIpodCopyWithImpl<$Res>
    implements $MenuAct_SendToIpodCopyWith<$Res> {
  _$MenuAct_SendToIpodCopyWithImpl(this._self, this._then);

  final MenuAct_SendToIpod _self;
  final $Res Function(MenuAct_SendToIpod) _then;

/// Create a copy of MenuAct
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? root = null,Object? tracks = null,}) {
  return _then(MenuAct_SendToIpod(
root: null == root ? _self.root : root // ignore: cast_nullable_to_non_nullable
as String,tracks: null == tracks ? _self._tracks : tracks // ignore: cast_nullable_to_non_nullable
as List<String>,
  ));
}


}

/// @nodoc


class MenuAct_RemoveFromIpod extends MenuAct {
  const MenuAct_RemoveFromIpod({required this.root, required  List<String> tracks}): _tracks = tracks,super._();
  

/// Their root.
 final  String root;
/// The songs.
 final  List<String> _tracks;
/// The songs.
 List<String> get tracks {
  if (_tracks is EqualUnmodifiableListView) return _tracks;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_tracks);
}


/// Create a copy of MenuAct
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$MenuAct_RemoveFromIpodCopyWith<MenuAct_RemoveFromIpod> get copyWith => _$MenuAct_RemoveFromIpodCopyWithImpl<MenuAct_RemoveFromIpod>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is MenuAct_RemoveFromIpod&&(identical(other.root, root) || other.root == root)&&const DeepCollectionEquality().equals(other.tracks, _tracks));
}


@override
int get hashCode {
    return Object.hash(runtimeType,root,const DeepCollectionEquality().hash(_tracks));
}

@override
String toString() {
    return 'MenuAct.removeFromIpod(root: $root, tracks: $tracks)';
}


}

/// @nodoc
abstract mixin class $MenuAct_RemoveFromIpodCopyWith<$Res> implements $MenuActCopyWith<$Res> {
  factory $MenuAct_RemoveFromIpodCopyWith(MenuAct_RemoveFromIpod value, $Res Function(MenuAct_RemoveFromIpod) _then) = _$MenuAct_RemoveFromIpodCopyWithImpl;
@useResult
$Res call({
 String root, List<String> tracks
});




}
/// @nodoc
class _$MenuAct_RemoveFromIpodCopyWithImpl<$Res>
    implements $MenuAct_RemoveFromIpodCopyWith<$Res> {
  _$MenuAct_RemoveFromIpodCopyWithImpl(this._self, this._then);

  final MenuAct_RemoveFromIpod _self;
  final $Res Function(MenuAct_RemoveFromIpod) _then;

/// Create a copy of MenuAct
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? root = null,Object? tracks = null,}) {
  return _then(MenuAct_RemoveFromIpod(
root: null == root ? _self.root : root // ignore: cast_nullable_to_non_nullable
as String,tracks: null == tracks ? _self._tracks : tracks // ignore: cast_nullable_to_non_nullable
as List<String>,
  ));
}


}

/// @nodoc


class MenuAct_ArtistPicture extends MenuAct {
  const MenuAct_ArtistPicture({required this.artist}): super._();
  

/// The artist.
 final  String artist;

/// Create a copy of MenuAct
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$MenuAct_ArtistPictureCopyWith<MenuAct_ArtistPicture> get copyWith => _$MenuAct_ArtistPictureCopyWithImpl<MenuAct_ArtistPicture>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is MenuAct_ArtistPicture&&(identical(other.artist, artist) || other.artist == artist));
}


@override
int get hashCode {
    return Object.hash(runtimeType,artist);
}

@override
String toString() {
    return 'MenuAct.artistPicture(artist: $artist)';
}


}

/// @nodoc
abstract mixin class $MenuAct_ArtistPictureCopyWith<$Res> implements $MenuActCopyWith<$Res> {
  factory $MenuAct_ArtistPictureCopyWith(MenuAct_ArtistPicture value, $Res Function(MenuAct_ArtistPicture) _then) = _$MenuAct_ArtistPictureCopyWithImpl;
@useResult
$Res call({
 String artist
});




}
/// @nodoc
class _$MenuAct_ArtistPictureCopyWithImpl<$Res>
    implements $MenuAct_ArtistPictureCopyWith<$Res> {
  _$MenuAct_ArtistPictureCopyWithImpl(this._self, this._then);

  final MenuAct_ArtistPicture _self;
  final $Res Function(MenuAct_ArtistPicture) _then;

/// Create a copy of MenuAct
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? artist = null,}) {
  return _then(MenuAct_ArtistPicture(
artist: null == artist ? _self.artist : artist // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc
mixin _$MenuFor {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is MenuFor);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'MenuFor()';
}


}

/// @nodoc
class $MenuForCopyWith<$Res>  {
$MenuForCopyWith(MenuFor _, $Res Function(MenuFor) __);
}


/// Adds pattern-matching-related methods to [MenuFor].
extension MenuForPatterns on MenuFor {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( MenuFor_Row value)?  row,TResult Function( MenuFor_Track value)?  track,TResult Function( MenuFor_Album value)?  album,TResult Function( MenuFor_List value)?  list,TResult Function( MenuFor_Shown value)?  shown,required TResult orElse(),}){
final _that = this;
switch (_that) {
case MenuFor_Row() when row != null:
return row(_that);case MenuFor_Track() when track != null:
return track(_that);case MenuFor_Album() when album != null:
return album(_that);case MenuFor_List() when list != null:
return list(_that);case MenuFor_Shown() when shown != null:
return shown(_that);case _:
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

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( MenuFor_Row value)  row,required TResult Function( MenuFor_Track value)  track,required TResult Function( MenuFor_Album value)  album,required TResult Function( MenuFor_List value)  list,required TResult Function( MenuFor_Shown value)  shown,}){
final _that = this;
switch (_that) {
case MenuFor_Row():
return row(_that);case MenuFor_Track():
return track(_that);case MenuFor_Album():
return album(_that);case MenuFor_List():
return list(_that);case MenuFor_Shown():
return shown(_that);}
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( MenuFor_Row value)?  row,TResult? Function( MenuFor_Track value)?  track,TResult? Function( MenuFor_Album value)?  album,TResult? Function( MenuFor_List value)?  list,TResult? Function( MenuFor_Shown value)?  shown,}){
final _that = this;
switch (_that) {
case MenuFor_Row() when row != null:
return row(_that);case MenuFor_Track() when track != null:
return track(_that);case MenuFor_Album() when album != null:
return album(_that);case MenuFor_List() when list != null:
return list(_that);case MenuFor_Shown() when shown != null:
return shown(_that);case _:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function( String key)?  row,TResult Function( String track)?  track,TResult Function( String title,  List<String> tracks)?  album,TResult Function( ListKind kind,  String name,  String? path,  List<String> tracks)?  list,TResult Function( String? artist)?  shown,required TResult orElse(),}) {final _that = this;
switch (_that) {
case MenuFor_Row() when row != null:
return row(_that.key);case MenuFor_Track() when track != null:
return track(_that.track);case MenuFor_Album() when album != null:
return album(_that.title,_that.tracks);case MenuFor_List() when list != null:
return list(_that.kind,_that.name,_that.path,_that.tracks);case MenuFor_Shown() when shown != null:
return shown(_that.artist);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function( String key)  row,required TResult Function( String track)  track,required TResult Function( String title,  List<String> tracks)  album,required TResult Function( ListKind kind,  String name,  String? path,  List<String> tracks)  list,required TResult Function( String? artist)  shown,}) {final _that = this;
switch (_that) {
case MenuFor_Row():
return row(_that.key);case MenuFor_Track():
return track(_that.track);case MenuFor_Album():
return album(_that.title,_that.tracks);case MenuFor_List():
return list(_that.kind,_that.name,_that.path,_that.tracks);case MenuFor_Shown():
return shown(_that.artist);}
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function( String key)?  row,TResult? Function( String track)?  track,TResult? Function( String title,  List<String> tracks)?  album,TResult? Function( ListKind kind,  String name,  String? path,  List<String> tracks)?  list,TResult? Function( String? artist)?  shown,}) {final _that = this;
switch (_that) {
case MenuFor_Row() when row != null:
return row(_that.key);case MenuFor_Track() when track != null:
return track(_that.track);case MenuFor_Album() when album != null:
return album(_that.title,_that.tracks);case MenuFor_List() when list != null:
return list(_that.kind,_that.name,_that.path,_that.tracks);case MenuFor_Shown() when shown != null:
return shown(_that.artist);case _:
  return null;

}
}

}

/// @nodoc


class MenuFor_Row extends MenuFor {
  const MenuFor_Row({required this.key}): super._();
  

/// Its key.
 final  String key;

/// Create a copy of MenuFor
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$MenuFor_RowCopyWith<MenuFor_Row> get copyWith => _$MenuFor_RowCopyWithImpl<MenuFor_Row>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is MenuFor_Row&&(identical(other.key, key) || other.key == key));
}


@override
int get hashCode {
    return Object.hash(runtimeType,key);
}

@override
String toString() {
    return 'MenuFor.row(key: $key)';
}


}

/// @nodoc
abstract mixin class $MenuFor_RowCopyWith<$Res> implements $MenuForCopyWith<$Res> {
  factory $MenuFor_RowCopyWith(MenuFor_Row value, $Res Function(MenuFor_Row) _then) = _$MenuFor_RowCopyWithImpl;
@useResult
$Res call({
 String key
});




}
/// @nodoc
class _$MenuFor_RowCopyWithImpl<$Res>
    implements $MenuFor_RowCopyWith<$Res> {
  _$MenuFor_RowCopyWithImpl(this._self, this._then);

  final MenuFor_Row _self;
  final $Res Function(MenuFor_Row) _then;

/// Create a copy of MenuFor
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? key = null,}) {
  return _then(MenuFor_Row(
key: null == key ? _self.key : key // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class MenuFor_Track extends MenuFor {
  const MenuFor_Track({required this.track}): super._();
  

/// Its id.
 final  String track;

/// Create a copy of MenuFor
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$MenuFor_TrackCopyWith<MenuFor_Track> get copyWith => _$MenuFor_TrackCopyWithImpl<MenuFor_Track>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is MenuFor_Track&&(identical(other.track, track) || other.track == track));
}


@override
int get hashCode {
    return Object.hash(runtimeType,track);
}

@override
String toString() {
    return 'MenuFor.track(track: $track)';
}


}

/// @nodoc
abstract mixin class $MenuFor_TrackCopyWith<$Res> implements $MenuForCopyWith<$Res> {
  factory $MenuFor_TrackCopyWith(MenuFor_Track value, $Res Function(MenuFor_Track) _then) = _$MenuFor_TrackCopyWithImpl;
@useResult
$Res call({
 String track
});




}
/// @nodoc
class _$MenuFor_TrackCopyWithImpl<$Res>
    implements $MenuFor_TrackCopyWith<$Res> {
  _$MenuFor_TrackCopyWithImpl(this._self, this._then);

  final MenuFor_Track _self;
  final $Res Function(MenuFor_Track) _then;

/// Create a copy of MenuFor
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? track = null,}) {
  return _then(MenuFor_Track(
track: null == track ? _self.track : track // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class MenuFor_Album extends MenuFor {
  const MenuFor_Album({required this.title, required  List<String> tracks}): _tracks = tracks,super._();
  

/// Its title.
 final  String title;
/// Its tracks, in the order they play.
 final  List<String> _tracks;
/// Its tracks, in the order they play.
 List<String> get tracks {
  if (_tracks is EqualUnmodifiableListView) return _tracks;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_tracks);
}


/// Create a copy of MenuFor
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$MenuFor_AlbumCopyWith<MenuFor_Album> get copyWith => _$MenuFor_AlbumCopyWithImpl<MenuFor_Album>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is MenuFor_Album&&(identical(other.title, title) || other.title == title)&&const DeepCollectionEquality().equals(other.tracks, _tracks));
}


@override
int get hashCode {
    return Object.hash(runtimeType,title,const DeepCollectionEquality().hash(_tracks));
}

@override
String toString() {
    return 'MenuFor.album(title: $title, tracks: $tracks)';
}


}

/// @nodoc
abstract mixin class $MenuFor_AlbumCopyWith<$Res> implements $MenuForCopyWith<$Res> {
  factory $MenuFor_AlbumCopyWith(MenuFor_Album value, $Res Function(MenuFor_Album) _then) = _$MenuFor_AlbumCopyWithImpl;
@useResult
$Res call({
 String title, List<String> tracks
});




}
/// @nodoc
class _$MenuFor_AlbumCopyWithImpl<$Res>
    implements $MenuFor_AlbumCopyWith<$Res> {
  _$MenuFor_AlbumCopyWithImpl(this._self, this._then);

  final MenuFor_Album _self;
  final $Res Function(MenuFor_Album) _then;

/// Create a copy of MenuFor
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? title = null,Object? tracks = null,}) {
  return _then(MenuFor_Album(
title: null == title ? _self.title : title // ignore: cast_nullable_to_non_nullable
as String,tracks: null == tracks ? _self._tracks : tracks // ignore: cast_nullable_to_non_nullable
as List<String>,
  ));
}


}

/// @nodoc


class MenuFor_List extends MenuFor {
  const MenuFor_List({required this.kind, required this.name, this.path, required  List<String> tracks}): _tracks = tracks,super._();
  

/// What list.
 final  ListKind kind;
/// Its name.
 final  String name;
/// A playlist's file.
 final  String? path;
/// Its tracks, in its order.
 final  List<String> _tracks;
/// Its tracks, in its order.
 List<String> get tracks {
  if (_tracks is EqualUnmodifiableListView) return _tracks;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_tracks);
}


/// Create a copy of MenuFor
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$MenuFor_ListCopyWith<MenuFor_List> get copyWith => _$MenuFor_ListCopyWithImpl<MenuFor_List>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is MenuFor_List&&(identical(other.kind, kind) || other.kind == kind)&&(identical(other.name, name) || other.name == name)&&(identical(other.path, path) || other.path == path)&&const DeepCollectionEquality().equals(other.tracks, _tracks));
}


@override
int get hashCode {
    return Object.hash(runtimeType,kind,name,path,const DeepCollectionEquality().hash(_tracks));
}

@override
String toString() {
    return 'MenuFor.list(kind: $kind, name: $name, path: $path, tracks: $tracks)';
}


}

/// @nodoc
abstract mixin class $MenuFor_ListCopyWith<$Res> implements $MenuForCopyWith<$Res> {
  factory $MenuFor_ListCopyWith(MenuFor_List value, $Res Function(MenuFor_List) _then) = _$MenuFor_ListCopyWithImpl;
@useResult
$Res call({
 ListKind kind, String name, String? path, List<String> tracks
});




}
/// @nodoc
class _$MenuFor_ListCopyWithImpl<$Res>
    implements $MenuFor_ListCopyWith<$Res> {
  _$MenuFor_ListCopyWithImpl(this._self, this._then);

  final MenuFor_List _self;
  final $Res Function(MenuFor_List) _then;

/// Create a copy of MenuFor
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? kind = null,Object? name = null,Object? path = freezed,Object? tracks = null,}) {
  return _then(MenuFor_List(
kind: null == kind ? _self.kind : kind // ignore: cast_nullable_to_non_nullable
as ListKind,name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,path: freezed == path ? _self.path : path // ignore: cast_nullable_to_non_nullable
as String?,tracks: null == tracks ? _self._tracks : tracks // ignore: cast_nullable_to_non_nullable
as List<String>,
  ));
}


}

/// @nodoc


class MenuFor_Shown extends MenuFor {
  const MenuFor_Shown({this.artist}): super._();
  

/// The artist it shows, if it shows one.
 final  String? artist;

/// Create a copy of MenuFor
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$MenuFor_ShownCopyWith<MenuFor_Shown> get copyWith => _$MenuFor_ShownCopyWithImpl<MenuFor_Shown>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is MenuFor_Shown&&(identical(other.artist, artist) || other.artist == artist));
}


@override
int get hashCode {
    return Object.hash(runtimeType,artist);
}

@override
String toString() {
    return 'MenuFor.shown(artist: $artist)';
}


}

/// @nodoc
abstract mixin class $MenuFor_ShownCopyWith<$Res> implements $MenuForCopyWith<$Res> {
  factory $MenuFor_ShownCopyWith(MenuFor_Shown value, $Res Function(MenuFor_Shown) _then) = _$MenuFor_ShownCopyWithImpl;
@useResult
$Res call({
 String? artist
});




}
/// @nodoc
class _$MenuFor_ShownCopyWithImpl<$Res>
    implements $MenuFor_ShownCopyWith<$Res> {
  _$MenuFor_ShownCopyWithImpl(this._self, this._then);

  final MenuFor_Shown _self;
  final $Res Function(MenuFor_Shown) _then;

/// Create a copy of MenuFor
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? artist = freezed,}) {
  return _then(MenuFor_Shown(
artist: freezed == artist ? _self.artist : artist // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}


}

// dart format on
